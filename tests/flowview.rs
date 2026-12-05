//! The flow (a note's rich text, `flow.xml`) as the window shows it: read from the note, measured
//! with the phone's fonts shipped beside the program, and laid out over the note's pages past a
//! cover, as the phone does (`Editor.flowStart`).

use onecoat_viewer::flow::{self, CharStyle, Paragraph, Run, TextFlow};
use onecoat_viewer::flowfonts::{FontSpec, Fonts};
use onecoat_viewer::flowview;
use onecoat_viewer::note::Note;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts");

fn note(pages: Value, flow: Option<&TextFlow>) -> Note {
    let m = json!({"format": "xnote", "dpi": 150, "pages": pages});
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut out);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(m.to_string().as_bytes()).unwrap();
        if let Some(f) = flow {
            z.start_file("flow.xml", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(&flow::write(f)).unwrap();
        }
        z.finish().unwrap();
    }
    Note::from_bytes(&out.into_inner()).unwrap()
}

fn para(text: &str, style: CharStyle) -> Paragraph {
    Paragraph { runs: vec![Run { text: text.into(), style }], ..Paragraph::default() }
}

fn rich() -> TextFlow {
    TextFlow {
        paragraphs: vec![
            Paragraph { heading_level: 1, ..para("Rich text", flow::heading_style()) },
            para("Bold words", CharStyle { bold: true, ..CharStyle::default() }),
            para("and italic ones", CharStyle { italic: true, ..CharStyle::default() }),
        ],
        ..TextFlow::default()
    }
}

const A4: (u32, u32) = (1240, 1754);

fn pages(n: usize, cover: bool) -> Value {
    Value::Array((0..n).map(|i| json!({"width": A4.0, "height": A4.1, "cover": cover && i == 0})).collect())
}

#[test]
fn the_fonts_ship_with_the_program_and_are_found() {
    // The source tree's fonts/ is one of the places looked in, so the tests (and a `nix build`,
    // which has nothing outside this folder) measure with the real files.
    let dir = flowview::fonts_dir().expect("fonts found");
    assert!(dir.join("roboto/regular.ttf").is_file(), "{dir:?}");
    // $ONECOAT_FONTS wins when it holds fonts, and is passed over when it does not.
    assert_eq!(flowview::fonts_dir_from(&[PathBuf::from("/nonexistent"), PathBuf::from(FONTS)]), Some(PathBuf::from(FONTS)));
    assert_eq!(flowview::fonts_dir_from(&[PathBuf::from("/nonexistent")]), None);
    // Every family keeps its licence beside it.
    for f in std::fs::read_dir(FONTS).unwrap() {
        let f = f.unwrap().path();
        assert!(f.join("LICENSE.txt").is_file(), "{f:?} has its licence");
        assert!(f.join("regular.ttf").is_file(), "{f:?} has a regular face");
    }
}

#[test]
fn a_note_without_flow_text_has_no_flow() {
    assert!(flowview::note_flow(&note(pages(1, false), None)).is_none());
    assert!(flowview::note_flow(&note(pages(1, false), Some(&TextFlow::default()))).is_none(), "an empty flow draws nothing");
}

#[test]
fn the_flow_is_read_from_the_note_and_laid_out_on_its_pages() {
    let n = note(pages(2, false), Some(&rich()));
    let f = flowview::note_flow(&n).expect("a flow");
    assert_eq!(f.paragraphs.len(), 3);
    let fonts = Fonts::new(FONTS);
    let frame = flowview::layout_note(&f, &n, &fonts);
    assert_eq!(frame.first_page, 0);
    let lines: Vec<_> = frame.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|(p, _)| *p == 0), "three short lines fit on the first page");
    // Inside the page's margins.
    let r = frame.pages[0].content_rect;
    assert!(r.x > 0.0 && r.right() < A4.0 as f64 && r.y > 0.0);
}

#[test]
fn a_cover_takes_none_of_the_flow() {
    let n = note(pages(2, true), Some(&rich()));
    let frame = flowview::layout_note(&flowview::note_flow(&n).unwrap(), &n, &Fonts::new(FONTS));
    assert_eq!(frame.first_page, 1);
    assert!(frame.lines().all(|(p, _)| p == 1));
    // A note that is only a cover still shows its flow, on that page.
    let n = note(pages(1, true), Some(&rich()));
    let frame = flowview::layout_note(&flowview::note_flow(&n).unwrap(), &n, &Fonts::new(FONTS));
    assert_eq!(frame.first_page, 0);
}

#[test]
fn every_font_the_flow_sets_is_drawn_from_a_shipped_file() {
    // What the window registers for drawing: one name per font file, the weight given apart
    // (variable families draw bold from the same file at weight 700).
    let fonts = Fonts::new(FONTS);
    let regular = flowview::face_of(&fonts, &FontSpec::new(12.0, "Inter", false, false));
    let bold = flowview::face_of(&fonts, &FontSpec::new(12.0, "Inter", true, false));
    assert_eq!(regular.name, bold.name, "Inter is one variable file");
    assert_eq!((regular.weight, bold.weight), (Some(400.0), Some(700.0)));
    let lato = flowview::face_of(&fonts, &FontSpec::new(12.0, "Lato", true, false));
    assert!(lato.path.ends_with("lato/bold.ttf") && lato.weight.is_none());
    let code = flowview::face_of(&fonts, &FontSpec::new(12.0, "Fira Code", false, true));
    assert!(code.fake_italic, "Fira Code has no italic: slanted when drawn");
    assert_ne!(lato.name, code.name);
}

#[test]
fn a_page_paints_its_words_in_their_fonts() {
    let n = note(pages(1, false), Some(&rich()));
    let fonts = Fonts::new(FONTS);
    let frame = flowview::layout_note(&flowview::note_flow(&n).unwrap(), &n, &fonts);
    let prims = onecoat_viewer::flowpaint::paint_page(&frame, 0, None, false);
    let runs: Vec<_> = prims
        .iter()
        .filter_map(|p| match p {
            onecoat_viewer::flowpaint::Prim::Text(g) => Some(g),
            _ => None,
        })
        .collect();
    // Word by word, each where layout put it.
    let text: Vec<&str> = runs.iter().map(|g| g.text.trim()).collect();
    assert!(["Rich", "text", "Bold", "words", "italic"].iter().all(|w| text.contains(w)), "{text:?}");
    assert!(runs.iter().any(|g| g.font.bold) && runs.iter().any(|g| g.font.italic));
    assert!(runs.iter().all(|g| fonts.data(&fonts.resolve(&g.font)).is_some()), "each from a shipped file");
}

#[test]
fn text_without_a_colour_is_dark_on_light_paper_and_light_on_dark_paper() {
    let white = note(pages(1, false), Some(&rich()));
    assert_eq!(flowview::layout_note(&flowview::note_flow(&white).unwrap(), &white, &Fonts::new(FONTS)).default_color, [28, 28, 28, 255]);
    let dark = note(json!([{"width": A4.0, "height": A4.1, "style": {"page_color": [32, 33, 36, 255]}}]), Some(&rich()));
    assert_eq!(flowview::auto_color(&dark), onecoat_viewer::flowlayout::DEFAULT_TEXT_COLOR);
}

#[test]
fn search_finds_words_of_the_flow_where_they_are_drawn() {
    let n = note(pages(2, false), Some(&rich()));
    let f = flowview::note_flow(&n).unwrap();
    let frame = flowview::layout_note(&f, &n, &Fonts::new(FONTS));
    let hits = flowview::find_in_flow(&f, &frame, "ITALIC");
    assert_eq!(hits.len(), 1, "case is ignored");
    let (page, [x0, y0, x1, y1]) = hits[0];
    assert_eq!(page, 0);
    let line = frame.pages[0].lines.iter().find(|l| l.para_index == 2).unwrap();
    assert_eq!((y0, y1), (line.top, line.bottom));
    assert_eq!(x0, line.caret_x(4), "\"and italic ones\": it starts at the 5th char");
    assert_eq!(x1, line.caret_x(10));
    assert!(flowview::find_in_flow(&f, &frame, "nowhere").is_empty());
}

#[test]
fn a_flow_edit_is_saved_into_the_note_and_undone_by_its_inverse() {
    use onecoat_viewer::doc::Doc;
    use onecoat_viewer::ops::Op;
    use std::sync::Arc;
    let bytes = {
        let m = json!({"format": "xnote", "dpi": 150, "pages": pages(1, false)});
        let mut out = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut out);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(m.to_string().as_bytes()).unwrap();
        z.finish().unwrap();
        out.into_inner()
    };
    let mut doc = Doc::from_bytes(&bytes).unwrap();
    let new = Arc::new(flow::write(&rich()));
    let op = Op::Flow { old: None, new: Some(new.clone()) };
    op.apply(&mut doc).unwrap();
    assert_eq!(flowview::note_flow(&doc.note()).unwrap().paragraphs.len(), 3);
    // Written into the file and read back.
    let again = Note::from_bytes(&doc.to_bytes().unwrap()).unwrap();
    assert_eq!(flowview::note_flow(&again).unwrap().paragraphs[1].plain_text(), "Bold words");
    // A second edit replaces it; undoing both leaves no flow.
    let mut edited = rich();
    edited.paragraphs[1].runs[0].text = "Changed".into();
    let op2 = Op::Flow { old: Some(new), new: Some(Arc::new(flow::write(&edited))) };
    op2.apply(&mut doc).unwrap();
    assert_eq!(flowview::note_flow(&doc.note()).unwrap().paragraphs[1].plain_text(), "Changed");
    op2.inverse().apply(&mut doc).unwrap();
    assert_eq!(flowview::note_flow(&doc.note()).unwrap().paragraphs[1].plain_text(), "Bold words");
    op.inverse().apply(&mut doc).unwrap();
    assert!(flowview::note_flow(&doc.note()).is_none());
    assert!(!doc.note().assets.contains_key(flowview::ENTRY));
}
