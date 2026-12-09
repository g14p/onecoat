//! `.xcanvas` infinite canvases (docs/xnote-format/05-xcanvas.md): made by "+ Add note", shown as
//! one unbounded page, edited and written back as a canvas.

use onecoat_viewer::create::{blank_canvas, blank_note, write_canvas, write_note};
use onecoat_viewer::doc::Doc;
use onecoat_viewer::note::Note;
use onecoat_viewer::ops::Op;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("onecoat-canvas-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn canvas(m: Value) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut out);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(m.to_string().as_bytes()).unwrap();
        z.finish().unwrap();
    }
    out.into_inner()
}

fn manifest(bytes: &[u8]) -> Value {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name("manifest.json").unwrap().read_to_string(&mut s).unwrap();
    serde_json::from_str(&s).unwrap()
}

fn stroke(x: f64, y: f64) -> Value {
    json!({"kind": "stroke", "rgba": [0, 0, 0, 255], "width": 4, "samples": [[x, y, 0.5], [x + 100.0, y + 50.0, 0.5]]})
}

#[test]
fn a_blank_canvas_is_a_canvas_with_no_pages() {
    let m = manifest(&blank_canvas("2026-12-04T10:00:00Z"));
    assert_eq!(m["format"], "xcanvas");
    assert!(m.get("pages").is_none());
    assert_eq!(m["items"], json!([]));
    assert_eq!(m["created"], "2026-12-04T10:00:00Z");
    // Plain white paper: no grid (INTENTIONS 92). "background" is xnotes' own field.
    assert_eq!(m["background"]["pattern"], "none");
    assert_eq!(m["background"]["paper_color"], json!([255, 255, 255, 255]));
    let n = Note::from_bytes(&blank_canvas("x")).unwrap();
    assert!(n.canvas);
    assert_eq!(n.pages.len(), 1, "shown as one page");
    assert_eq!(n.pages[0].origin, [0.0, 0.0]);
    assert!(n.pages[0].width >= 1000.0 && n.pages[0].height >= 1000.0);
}

#[test]
fn the_canvas_page_grows_with_what_is_on_it_both_ways() {
    let n = Note::from_bytes(&canvas(json!({"format": "xcanvas", "items": [stroke(-700.0, -300.0), stroke(5000.0, 4000.0)]}))).unwrap();
    let p = &n.pages[0];
    assert!(p.origin[0] <= -700.0 && p.origin[1] <= -300.0, "{:?}", p.origin);
    assert!(p.origin[0] + p.width >= 5100.0 && p.origin[1] + p.height >= 4050.0);
    // Room is left around it to draw on, and the edges move in steps (so they stay put while drawing).
    assert!(p.origin[0] <= -700.0 - 300.0);
    assert_eq!(p.origin[0] % 256.0, 0.0);
    assert_eq!(p.items.len(), 2);
}

#[test]
fn the_background_is_the_canvas_pattern() {
    let m = json!({"format": "xcanvas", "background": {"pattern": "dots", "spacing": 40.0, "pattern_color": [1, 2, 3, 4], "paper_color": [250, 240, 230, 255]}, "items": []});
    let p = &Note::from_bytes(&canvas(m)).unwrap().pages[0];
    assert_eq!(p.style.pattern, onecoat_viewer::note::Pattern::Dots);
    assert_eq!(p.style.spacing, 40.0);
    assert_eq!(p.style.pattern_color, [1, 2, 3, 4]);
    assert_eq!(p.style.page_color, Some([250, 240, 230, 255]));
}

#[test]
fn a_canvas_is_edited_as_one_page_and_written_back_as_a_canvas() {
    let m = json!({"format": "xcanvas", "version": 1, "writer": 47, "view": {"cx": 1.0, "cy": 2.0, "zoom": 0.5},
        "waypoints": [{"name": "Ideas", "cx": 900, "cy": -200, "zoom": 0.5}], "items": [stroke(-50.0, 10.0)]});
    let mut d = Doc::from_bytes(&canvas(m.clone())).unwrap();
    assert!(d.is_canvas());
    assert_eq!(d.page_count(), 1);
    assert_eq!(d.items(0), [stroke(-50.0, 10.0)], "items as they are: no coordinates changed");
    Op::Add { page: 0, at: 1, item: stroke(300.0, 300.0) }.apply(&mut d).unwrap();
    let out = manifest(&d.to_bytes().unwrap());
    assert_eq!(out["format"], "xcanvas");
    assert!(out.get("pages").is_none(), "{out}");
    assert_eq!(out["items"], json!([stroke(-50.0, 10.0), stroke(300.0, 300.0)]));
    for k in ["version", "writer", "view", "waypoints"] {
        assert_eq!(out[k], m[k], "{k} kept");
    }
    // Read again, nothing changes.
    let again = Doc::from_bytes(&d.to_bytes().unwrap()).unwrap();
    assert_eq!(again.to_bytes().unwrap(), d.to_bytes().unwrap());
}

#[test]
fn pages_cannot_be_added_to_a_canvas() {
    let mut d = Doc::from_bytes(&blank_canvas("x")).unwrap();
    assert!(Op::AddPage { at: 1, page: json!({"items": []}) }.apply(&mut d).is_err());
    assert_eq!(d.page_count(), 1);
}

#[test]
fn canvases_are_listed_found_and_named_beside_notes() {
    let d = tmp("library");
    let a = write_canvas(&d, "Untitled", &blank_canvas("x")).unwrap();
    let b = write_note(&d, "Untitled", &blank_note("x")).unwrap();
    assert_eq!(a.file_name().unwrap(), "Untitled.xcanvas");
    assert_eq!(b.file_name().unwrap(), "Untitled 2.xnote", "a title is not taken twice, whatever the kind");
    let lib = onecoat_viewer::library::scan(&d);
    let mut titles: Vec<&str> = lib.notes.iter().map(|n| n.title.as_str()).collect();
    titles.sort();
    assert_eq!(titles, ["Untitled", "Untitled 2"]);
    let mut ix = onecoat_viewer::finder::Index::default();
    ix.refresh(&d);
    let hits = onecoat_viewer::finder::search(&ix.docs(), &d, "untitled", 50);
    assert_eq!(hits.len(), 2);
    // Renaming keeps the kind.
    let r = onecoat_viewer::files::rename_note(&a, "Whiteboard").unwrap();
    assert_eq!(r.file_name().unwrap(), "Whiteboard.xcanvas");
    assert!(Note::open(&r).unwrap().canvas);
}
