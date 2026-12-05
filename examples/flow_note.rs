//! Writes a two-page note whose flow shows the rich text OneCoat draws: headings, bold, italic,
//! underline, strikethrough, colours, highlight, sizes, fonts, code, lists, checkboxes, a quote,
//! a callout and a rule.
//!
//!     cargo run --example flow_note -- /tmp/rich.xnote

use onecoat_viewer::flow::{self, heading_style, Callout, CharStyle, ListKind, Paragraph, Quote, Run, TextFlow};
use std::io::Write;

fn run(text: &str, style: CharStyle) -> Run {
    Run { text: text.into(), style }
}

fn plain(text: &str) -> Run {
    run(text, CharStyle::default())
}

fn para(runs: Vec<Run>) -> Paragraph {
    Paragraph { runs, ..Paragraph::default() }
}

fn main() {
    let out = std::env::args().nth(1).expect("an output path");
    let b = CharStyle { bold: true, ..CharStyle::default() };
    let i = CharStyle { italic: true, ..CharStyle::default() };
    let mut ps = vec![
        Paragraph { heading_level: 1, ..para(vec![run("Rich text in OneCoat", heading_style())]) },
        para(vec![
            plain("This page is the note's "),
            run("flow", b.clone()),
            plain(": "),
            run("italic", i.clone()),
            plain(", "),
            run("bold italic", CharStyle { bold: true, italic: true, ..CharStyle::default() }),
            plain(", "),
            run("underlined", CharStyle { underline: true, ..CharStyle::default() }),
            plain(", "),
            run("struck through", CharStyle { strike: true, ..CharStyle::default() }),
            plain(", "),
            run("red", CharStyle { color: Some([0xd3, 0x2f, 0x2f]), ..CharStyle::default() }),
            plain(", "),
            run("highlighted", CharStyle { highlight: Some([0xff, 0xeb, 0x3b]), ..CharStyle::default() }),
            plain(", "),
            run("larger", CharStyle { size_pt: Some(18.0), ..CharStyle::default() }),
            plain(" and "),
            run("inline code", CharStyle { code: true, ..CharStyle::default() }),
            plain(". Long lines wrap where the phone wraps them, because both measure with the same font files."),
        ]),
        Paragraph { heading_level: 2, ..para(vec![run("Fonts", heading_style())]) },
        para(vec![run("Lora, a serif. ", CharStyle { face: Some("Lora".into()), ..CharStyle::default() }), run("Lora bold.", CharStyle { face: Some("Lora".into()), bold: true, ..CharStyle::default() })]),
        para(vec![run("Inter regular, ", CharStyle { face: Some("Inter".into()), ..CharStyle::default() }), run("Inter bold (variable font).", CharStyle { face: Some("Inter".into()), bold: true, ..CharStyle::default() })]),
        para(vec![run("Playfair Display italic.", CharStyle { face: Some("Playfair Display".into()), italic: true, ..CharStyle::default() })]),
        para(vec![run("Fira Code has no italic: slanted.", CharStyle { face: Some("Fira Code".into()), italic: true, ..CharStyle::default() })]),
        Paragraph { heading_level: 2, ..para(vec![run("Lists", heading_style())]) },
    ];
    for t in ["Bullets", "as on the phone"] {
        ps.push(Paragraph { list: ListKind::Bullet, ..para(vec![plain(t)]) });
    }
    ps.push(Paragraph { list: ListKind::Bullet, indent: 1, ..para(vec![plain("indented one level")]) });
    for t in ["Numbered", "lists count"] {
        ps.push(Paragraph { list: ListKind::Ordered, ..para(vec![plain(t)]) });
    }
    ps.push(Paragraph { list: ListKind::Check, checked: true, ..para(vec![plain("A done task")]) });
    ps.push(Paragraph { list: ListKind::Check, ..para(vec![plain("An open task")]) });
    ps.push(Paragraph { quote: Some(Quote { id: 1, kind: None }), ..para(vec![plain("A quote: text set off with a bar.")]) });
    ps.push(Paragraph { quote: Some(Quote { id: 2, kind: Some(Callout::Note) }), ..para(vec![plain("A callout, with its title and icon.")]) });
    ps.push(Paragraph { rule: true, ..para(vec![]) });
    for l in ["fn main() {", "    println!(\"code lines\");", "}"] {
        ps.push(Paragraph { code_lang: Some("rust".into()), ..para(vec![plain(l)]) });
    }
    ps.push(Paragraph { break_before: true, ..para(vec![plain("After a page break, the flow goes on on the next page.")]) });
    let f = TextFlow { paragraphs: ps, ..TextFlow::default() };
    let m = serde_json::json!({"format": "xnote", "dpi": 150, "pages": [{"width": 1240, "height": 1754}, {"width": 1240, "height": 1754}]});
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(m.to_string().as_bytes()).unwrap();
        z.start_file("flow.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&flow::write(&f)).unwrap();
        z.finish().unwrap();
    }
    std::fs::write(&out, buf.into_inner()).unwrap();
    println!("wrote {out}");
}
