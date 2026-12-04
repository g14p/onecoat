//! xtemplate page templates (the xnotes app's TemplateReader/TemplateEval, SPEC in
//! app/src/main/assets/templates/AI.md): reading, expressions, layout, painting, and how a note
//! names and carries them.

use onecoat_viewer::note::Note;
use onecoat_viewer::template::{eval_expr, format_value, literal_length, parse_color, Axis, PageSpec, Prim, Template};
use std::collections::HashMap;
use std::io::Write;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/templates");

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIX}/{name}")).unwrap()
}

fn a4() -> PageSpec {
    PageSpec::new(210.0, 297.0)
}

// --- expressions ---

#[test]
fn expressions_use_units_percent_names_and_functions() {
    let e = |s: &str, axis| eval_expr(s, 200.0, 100.0, &[("spacing", 8.0)], axis);
    assert_eq!(e("10mm + 2cm", Axis::Plain), Ok(30.0));
    assert!((e("1in", Axis::Plain).unwrap() - 25.4).abs() < 1e-9);
    assert!((e("72pt", Axis::Plain).unwrap() - 25.4).abs() < 1e-9);
    assert_eq!(e("50%", Axis::X), Ok(100.0));
    assert_eq!(e("50%", Axis::Y), Ok(50.0));
    assert_eq!(e("50%", Axis::Short), Ok(50.0));
    assert_eq!(e("100% - spacing", Axis::Y), Ok(92.0));
    assert_eq!(e("min(W, H) / 2", Axis::Plain), Ok(50.0));
    assert_eq!(e("max(1, 2, 3)", Axis::Plain), Ok(3.0));
    assert_eq!(e("-(2 + 3) * 2", Axis::Plain), Ok(-10.0));
    assert_eq!(e("mod(-1, 3)", Axis::Plain), Ok(2.0));
    assert_eq!(e("round(-2.5)", Axis::Plain), Ok(-3.0));
    assert!((e("sin(90)", Axis::Plain).unwrap() - 1.0).abs() < 1e-12, "degrees");
    assert!((e("2 * pi", Axis::Plain).unwrap() - std::f64::consts::TAU).abs() < 1e-12);
    assert!(e("1 / 0", Axis::Plain).is_err());
    assert!(e("nope + 1", Axis::Plain).is_err());
    assert!(e("sqrt(1, 2)", Axis::Plain).is_err());
    assert!(e("3 +", Axis::Plain).is_err());
    assert!(e("2 furlongs", Axis::Plain).is_err());
}

#[test]
fn literal_lengths() {
    assert_eq!(literal_length("8mm"), Some(8.0));
    assert_eq!(literal_length(" 2cm "), Some(20.0));
    assert_eq!(literal_length("3"), Some(3.0));
    assert!((literal_length("1in").unwrap() - 25.4).abs() < 1e-9);
    assert_eq!(literal_length("W / 2"), None);
}

#[test]
fn colours_parse_as_css_does() {
    assert_eq!(parse_color("#f4f8fb"), Some([0xf4, 0xf8, 0xfb, 255]));
    assert_eq!(parse_color("#0416344d"), Some([0x04, 0x16, 0x34, 0x4d]));
    assert_eq!(parse_color("#abc"), Some([0xaa, 0xbb, 0xcc, 255]));
    assert_eq!(parse_color("steelblue"), Some([70, 130, 180, 255]));
    assert_eq!(parse_color("rgba(255, 0, 0, 0.5)"), Some([255, 0, 0, 128]));
    assert_eq!(parse_color("rgb(100%, 0%, 0%)"), Some([255, 0, 0, 255]));
    assert_eq!(parse_color("none"), None);
    assert_eq!(parse_color("#12"), None);
}

#[test]
fn text_values_print_like_the_app() {
    assert_eq!(format_value(3.0, None), "3");
    assert_eq!(format_value(-0.0, None), "0");
    assert_eq!(format_value(2.5, None), "2.5");
    assert_eq!(format_value(1.0 / 3.0, None), "0.333");
    assert_eq!(format_value(7.0, Some(2)), "07");
    assert_eq!(format_value(-7.0, Some(3)), "-007");
}

// --- reading ---

#[test]
fn reads_a_plain_template() {
    let t = Template::from_bytes(&fixture("lines.xtemplate")).unwrap();
    assert_eq!(t.name, "Lines");
    assert!(!t.cover);
    assert_eq!(t.params.len(), 1);
    assert_eq!(t.spacing_param().map(|p| p.name.as_str()), Some("spacing"));
}

#[test]
fn reads_a_packaged_template_with_its_picture() {
    let t = Template::from_bytes(&fixture("cover-floe.xtemplate")).unwrap();
    assert_eq!(t.name, "Floe");
    assert!(t.cover);
    assert!(t.has_picture("images/floe.webp"));
}

#[test]
fn refuses_what_is_not_a_template() {
    assert!(Template::from_bytes(b"{\"items\": []}").is_err(), "no version");
    assert!(Template::from_bytes(b"{\"xtemplate\": 1}").is_err(), "no items");
    assert!(Template::from_bytes(b"not json").is_err());
}

#[test]
fn unusable_nodes_are_dropped_not_fatal() {
    let t = Template::from_bytes(
        br#"{"xtemplate":1,"items":[
            {"type":"wobble"},
            {"type":"hline","y":"oops +"},
            {"type":"hline","y":"10mm"}
        ]}"#,
    )
    .unwrap();
    let out = t.layout(&a4());
    assert_eq!(out.prim_count(), 1);
}

// --- layout ---

fn strokes(out: &onecoat_viewer::template::Output) -> Vec<Vec<f64>> {
    out.layers.iter().flat_map(|l| l.prims.iter()).filter_map(|p| if let Prim::Stroke { pts, .. } = p { Some(pts.clone()) } else { None }).collect()
}

#[test]
fn lines_rule_the_page_but_not_its_edge() {
    let t = Template::from_bytes(&fixture("lines.xtemplate")).unwrap();
    let mut page = a4();
    page.numbers.insert("spacing".into(), 10.0);
    let out = t.layout(&page);
    let lines = strokes(&out);
    // 10, 20, ... 290: the line at y = 0 lies on the paper's edge and is dropped (SPEC §7.2).
    assert_eq!(lines.len(), 29, "{lines:?}");
    assert!(lines.iter().all(|l| l[0] == 0.0 && l[2] == 210.0 && l[1] == l[3]));
    assert_eq!(lines[0][1], 10.0);
    // Ink colour, default stroke width from the template's top level.
    assert_eq!(out.layers[0].color, page.ink);
    let Prim::Stroke { width, .. } = &out.layers[0].prims[0] else { panic!() };
    assert!((width - 0.254).abs() < 1e-9);
}

#[test]
fn params_are_clamped_to_their_range() {
    let t = Template::from_bytes(&fixture("lines.xtemplate")).unwrap();
    let mut page = a4();
    page.numbers.insert("spacing".into(), 0.001);
    let n = strokes(&t.layout(&page)).len();
    // The minimum spacing is 2.709333 mm: 297 / 2.709333 lines, not millions.
    assert!((100..=110).contains(&n), "{n}");
}

#[test]
fn hexagons_repeat_on_both_axes() {
    let t = Template::from_bytes(&fixture("hexagons.xtemplate")).unwrap();
    let out = t.layout(&a4());
    assert!(out.prim_count() > 300, "{}", out.prim_count());
}

#[test]
fn hatches_cross_the_page() {
    let t = Template::from_bytes(&fixture("isometric.xtemplate")).unwrap();
    let out = t.layout(&a4());
    let lines = strokes(&out);
    assert!(lines.len() > 50);
    for l in &lines {
        for k in 0..l.len() / 2 {
            assert!((-1e-6..=210.0 + 1e-6).contains(&l[2 * k]) && (-1e-6..=297.0 + 1e-6).contains(&l[2 * k + 1]), "{l:?}");
        }
    }
}

#[test]
fn text_is_drawn_as_filled_glyphs_in_the_accent() {
    let t = Template::from_bytes(&fixture("cornell.xtemplate")).unwrap();
    let page = a4();
    let out = t.layout(&page);
    let accent: Vec<_> = out.layers.iter().filter(|l| l.color == page.accent).collect();
    assert!(accent.iter().any(|l| l.prims.iter().any(|p| matches!(p, Prim::Fill { .. }))), "the three labels");
}

#[test]
fn interpolated_text_and_index_names() {
    let t = Template::from_bytes(&fixture("daily-planner.xtemplate")).unwrap();
    let out = t.layout(&a4());
    assert!(out.layers.iter().any(|l| l.prims.iter().any(|p| matches!(p, Prim::Fill { .. }))));
}

#[test]
fn colour_params_and_group_opacity() {
    let t = Template::from_bytes(
        br##"{"xtemplate":1,"params":{"paint":{"type":"color","default":"#00ff00"}},
             "items":[{"type":"group","opacity":0.5,"children":[{"type":"rect","fill":"paint","stroke":"none"}]}]}"##,
    )
    .unwrap();
    let out = t.layout(&a4());
    assert_eq!(out.layers.len(), 1);
    assert_eq!(out.layers[0].color, [0, 255, 0, 128]);
    let mut page = a4();
    page.colors.insert("paint".into(), [0, 0, 255, 255]);
    assert_eq!(t.layout(&page).layers[0].color, [0, 0, 255, 128]);
}

// --- painting ---

fn pixel(r: &onecoat_viewer::template::Rendered, x: usize, y: usize) -> [u8; 4] {
    let i = (y * r.width + x) * 4;
    [r.rgba[i], r.rgba[i + 1], r.rgba[i + 2], r.rgba[i + 3]]
}

#[test]
fn a_cover_paints_its_picture_and_label() {
    let t = Template::from_bytes(&fixture("cover-floe.xtemplate")).unwrap();
    let page = a4();
    let r = t.render(&page, 1.0).unwrap();
    assert_eq!((r.width, r.height), (210, 297));
    // Fully covered by the photo: nothing transparent, nothing white.
    let mid = pixel(&r, 105, 200);
    assert_eq!(mid[3], 255);
    assert!(mid[..3] != [255, 255, 255]);
    // The bookplate label sits a fifth of the way down, centred: its off-white fill.
    let label = pixel(&r, 105, (297.0 * 0.2) as usize);
    assert!(label.iter().take(3).all(|c| *c > 200), "{label:?}");
}

#[test]
fn ruling_paints_thin_lines_on_transparent_paper() {
    let t = Template::from_bytes(&fixture("lines.xtemplate")).unwrap();
    let mut page = a4();
    page.numbers.insert("spacing".into(), 10.0);
    let r = t.render(&page, 4.0).unwrap();
    assert_eq!(pixel(&r, 100, 4 * 15)[3], 0, "between lines");
    assert!(pixel(&r, 100, 4 * 10)[3] > 0, "on a line");
}

#[test]
fn render_covers_the_margins_too() {
    let t = Template::from_bytes(&fixture("cover-floe.xtemplate")).unwrap();
    let mut page = a4();
    page.paper = [-10.0, 0.0, 230.0, 297.0];
    let r = t.render(&page, 1.0).unwrap();
    assert_eq!(r.width, 230);
}

// --- in a note ---

fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut out);
        for (name, data) in entries {
            z.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }
    out.into_inner()
}

#[test]
fn a_note_carries_its_templates_and_pages_name_them() {
    let manifest = serde_json::json!({
        "format": "xnote", "dpi": 150, "writer": 100,
        "style": { "template": "floe", "params": { "labelSize": 0.5 }, "accent_color": [1, 2, 3, 255] },
        "pages": [
            { "width": 1240.0, "height": 1754.0, "cover": true },
            { "width": 1240.0, "height": 1754.0, "style": { "template": "ruled", "spacing": 59.05511811 } },
            { "width": 1240.0, "height": 1754.0, "style": { "pattern": "lines" } },
            { "width": 1240.0, "height": 1754.0, "style": { "pattern": "none" } }
        ]
    });
    let bytes = zip(&[
        ("manifest.json", manifest.to_string().as_bytes()),
        ("assets/template-floe.xtemplate", &fixture("cover-floe.xtemplate")),
        ("templates/ruled.xtemplate", &fixture("lines.xtemplate")),
    ]);
    let n = Note::from_bytes(&bytes).unwrap();
    assert_eq!(n.pages[0].style.template.as_deref(), Some("floe"));
    assert_eq!(n.pages[1].style.template.as_deref(), Some("ruled"));
    assert_eq!(n.pages[2].style.template, None);
    assert_eq!(n.pages[3].style.template, None);

    let (t, spec) = n.template_page(0).unwrap();
    assert!(t.cover);
    assert!((spec.width - 210.0).abs() < 0.1, "{}", spec.width);
    assert_eq!(spec.numbers.get("labelSize"), Some(&0.5), "the note's settings reach a page showing its template");
    assert_eq!(spec.accent, [1, 2, 3, 255]);

    let (t, spec) = n.template_page(1).unwrap();
    assert_eq!(t.name, "Lines");
    // 59.055 content px at 150 dpi is 10 mm, given to the spacing param.
    assert!((spec.numbers["spacing"] - 10.0).abs() < 1e-6);
    assert!(!spec.numbers.contains_key("labelSize"), "the note's settings belong to the template it shows");
    assert_ne!(spec.accent, [1, 2, 3, 255]);

    assert!(n.template_page(2).is_none(), "built-in rulings are drawn by the viewer");
    assert!(n.template_page(3).is_none());

    // Notes from builds before 67 let every page borrow the note's colours.
    let mut old = manifest.clone();
    old["writer"] = serde_json::json!(60);
    let bytes = zip(&[("manifest.json", old.to_string().as_bytes()), ("templates/ruled.xtemplate", &fixture("lines.xtemplate"))]);
    let n = Note::from_bytes(&bytes).unwrap();
    assert_eq!(n.template_page(1).unwrap().1.accent, [1, 2, 3, 255]);
}

#[test]
fn a_missing_or_broken_template_leaves_the_page_plain() {
    let manifest = serde_json::json!({
        "format": "xnote",
        "pages": [ { "style": { "template": "gone" } }, { "style": { "template": "bad" } } ]
    });
    let bytes = zip(&[("manifest.json", manifest.to_string().as_bytes()), ("templates/bad.xtemplate", b"{nope")]);
    let n = Note::from_bytes(&bytes).unwrap();
    assert!(n.template_page(0).is_none());
    assert!(n.template_page(1).is_none());
    let _: HashMap<String, f64> = HashMap::new();
}
