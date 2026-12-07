//! The flow as Markdown and back, for the developer's Markdown + vim editing (profile.md): what
//! each kind of text is written as, that reading it back gives the same flow, and that editing one
//! line leaves everything else as it was (fonts, sizes, alignment that Markdown cannot say).

use onecoat_viewer::flow::*;
use onecoat_viewer::markdown::{from_markdown, line_paragraphs, to_markdown, DEFAULT_HIGHLIGHT};

fn run(text: &str, style: CharStyle) -> Run {
    Run { text: text.into(), style }
}

fn plain(text: &str) -> Run {
    run(text, CharStyle::default())
}

fn para(runs: Vec<Run>) -> Paragraph {
    Paragraph { runs, ..Default::default() }
}

fn flow(paragraphs: Vec<Paragraph>) -> TextFlow {
    TextFlow { paragraphs, ..Default::default() }
}

fn bold() -> CharStyle {
    CharStyle { bold: true, ..Default::default() }
}

/// Read [md] as a new note (nothing to keep from before).
fn fresh(md: &str) -> TextFlow {
    from_markdown(md, &TextFlow::default()).flow
}

/// A note with one of everything.
fn rich() -> TextFlow {
    let quote = Quote { id: 7, kind: None };
    let tip = Quote { id: 8, kind: Some(Callout::Tip) };
    let mut f = flow(vec![
        Paragraph { runs: vec![run("Title", heading_style())], heading_level: 1, ..Default::default() },
        para(vec![plain("Plain "), run("bold", bold()), plain(", "), run("italic", CharStyle { italic: true, ..Default::default() }), plain(" and "), run("both", CharStyle { bold: true, italic: true, ..Default::default() }), plain(".")]),
        para(vec![run("under", CharStyle { underline: true, ..Default::default() }), plain(" "), run("struck", CharStyle { strike: true, ..Default::default() }), plain(" "), run("x = 1", CharStyle { code: true, ..Default::default() })]),
        para(vec![run("red", CharStyle { color: Some([0xc0, 0, 0]), ..Default::default() }), plain(" "), run("marked", CharStyle { highlight: Some(DEFAULT_HIGHLIGHT), ..Default::default() }), plain(" "), run("green mark", CharStyle { highlight: Some([0, 0xff, 0]), ..Default::default() })]),
        para(vec![run("serif 14", CharStyle { face: Some("serif".into()), size_pt: Some(14.0), ..Default::default() }), plain(" "), run("a link", CharStyle { link: Some("https://example.org/a".into()), ..Default::default() })]),
        Paragraph { runs: vec![plain("one")], list: ListKind::Bullet, ..Default::default() },
        Paragraph { runs: vec![plain("nested")], list: ListKind::Bullet, indent: 1, ..Default::default() },
        Paragraph { runs: vec![plain("first")], list: ListKind::Ordered, ..Default::default() },
        Paragraph { runs: vec![plain("second")], list: ListKind::Ordered, ..Default::default() },
        Paragraph { runs: vec![plain("done")], list: ListKind::Check, checked: true, ..Default::default() },
        Paragraph { runs: vec![plain("todo")], list: ListKind::Check, ..Default::default() },
        Paragraph { runs: vec![plain("quoted")], quote: Some(quote), ..Default::default() },
        Paragraph { runs: vec![plain("a tip")], quote: Some(tip), ..Default::default() },
        Paragraph { runs: vec![plain("fn main() {")], code_lang: Some("rust".into()), ..Default::default() },
        Paragraph { runs: vec![plain("    println!(\"*hi*\");")], code_lang: Some("rust".into()), ..Default::default() },
        Paragraph { runs: vec![plain("}")], code_lang: Some("rust".into()), ..Default::default() },
        Paragraph { rule: true, ..Default::default() },
        Paragraph { runs: vec![plain("On a new page")], break_before: true, break_to_page: Some(2), align: Align::Center, ..Default::default() },
        para(vec![run("E = mc^2", CharStyle { math: true, ..Default::default() })]),
        para(vec![]),
    ]);
    // A 2×2 table, then a paragraph after it.
    f.tables.push(FlowTable { widths: vec![0.3, 0.7], min_heights: vec![0.0, 0.0], style: TableStyle { header_row: true, banded: true, ..Default::default() }, width: 0.8 });
    for (k, t) in ["Name", "Value", "a", "b|c"].iter().enumerate() {
        f.paragraphs.push(Paragraph { runs: vec![plain(t)], table: Some(0), cell_start: true, align: if k % 2 == 1 { Align::Right } else { Align::Left }, ..Default::default() });
    }
    f.paragraphs.push(para(vec![plain("after")]));
    f
}

#[test]
fn each_kind_of_text_is_written_as_the_markdown_a_developer_expects() {
    let md = to_markdown(&rich());
    let lines: Vec<&str> = md.lines().collect();
    assert_eq!(lines[0], "# Title");
    assert_eq!(lines[1], "Plain **bold**, *italic* and ***both***.");
    assert_eq!(lines[2], "<u>under</u> ~~struck~~ `x = 1`");
    assert_eq!(lines[3], "<span style=\"color:#c00000\">red</span> ==marked== <mark style=\"background:#00ff00\">green mark</mark>");
    assert_eq!(lines[4], "<span style=\"font-family:serif;font-size:14pt\">serif 14</span> [a link](https://example.org/a)");
    assert_eq!(&lines[5..11], ["- one", "  - nested", "1. first", "2. second", "- [x] done", "- [ ] todo"]);
    assert_eq!(&lines[11..14], ["> quoted", "> [!TIP]", "> a tip"]);
    assert_eq!(&lines[14..19], ["```rust", "fn main() {", "    println!(\"*hi*\");", "}", "```"]);
    assert_eq!(&lines[19..22], ["---", "\\pagebreak", "On a new page"]);
    assert_eq!(lines[22], "$E = mc^2$");
    assert_eq!(lines[23], "");
    assert_eq!(&lines[24..27], ["| Name | Value |", "| --- | ---: |", "| a | b\\|c |"]);
    assert_eq!(lines[27], "after");
}

#[test]
fn unchanged_markdown_gives_back_the_very_same_flow() {
    let f = rich();
    assert_eq!(from_markdown(&to_markdown(&f), &f).flow, f);
}

#[test]
fn markdown_read_into_a_new_note_says_what_it_shows() {
    // Without anything to keep, what Markdown can say comes back; what it cannot (alignment, the
    // break's page, the table's widths and look) takes the defaults.
    let f = rich();
    let back = fresh(&to_markdown(&f));
    assert_eq!(back.paragraphs.len(), f.paragraphs.len());
    for (a, b) in f.paragraphs.iter().zip(&back.paragraphs) {
        assert_eq!(a.runs, b.runs, "{:?}", a.plain_text());
        assert_eq!((a.heading_level, a.list, a.checked, a.indent, &a.code_lang, a.rule, a.break_before), (b.heading_level, b.list, b.checked, b.indent, &b.code_lang, b.rule, b.break_before), "{:?}", a.plain_text());
        assert_eq!(a.quote.map(|q| q.kind), b.quote.map(|q| q.kind));
        assert_eq!(a.table.is_some(), b.table.is_some());
    }
    assert_eq!(back.paragraphs[back.paragraphs.len() - 2].align, Align::Right, "the column's alignment");
    assert_eq!(back.tables[0].cols(), 2);
}

#[test]
fn editing_one_line_keeps_everything_else_and_what_markdown_cannot_say() {
    let mut f = rich();
    f.paragraphs[1].align = Align::Justify;
    f.paragraphs[2].runs.iter_mut().for_each(|r| r.style.face = Some("Roboto Slab".into()));
    let md = to_markdown(&f);
    // Change a word in the first paragraph and the second paragraph, and insert a line.
    let edited = md.replacen("Plain ", "Simple ", 1).replacen("<u>under</u>", "<u>underlined</u>", 1).replacen("- one", "- zero\n- one", 1);
    let back = from_markdown(&edited, &f).flow;
    assert_eq!(back.paragraphs.len(), f.paragraphs.len() + 1);
    assert_eq!(back.paragraphs[1].plain_text(), "Simple bold, italic and both.");
    assert_eq!(back.paragraphs[1].align, Align::Justify, "the changed line keeps its paragraph's alignment");
    assert!(back.paragraphs[2].runs.iter().all(|r| r.style.face.as_deref() == Some("Roboto Slab")), "and a font the whole paragraph had");
    assert_eq!(back.paragraphs[5].plain_text(), "zero");
    // Untouched paragraphs are as they were, the page break with its page.
    let on_new_page = back.paragraphs.iter().find(|p| p.plain_text() == "On a new page").unwrap();
    assert_eq!((on_new_page.break_to_page, on_new_page.align), (Some(2), Align::Center));
    assert_eq!(back.tables, f.tables, "the table is untouched: widths and look kept");
}

#[test]
fn a_changed_table_keeps_its_look_and_widths() {
    let f = rich();
    let md = to_markdown(&f).replace("| a | b\\|c |", "| a | b\\|c |\n| x | y |");
    let back = from_markdown(&md, &f).flow;
    assert_eq!(back.tables.len(), 1);
    let t = &back.tables[0];
    assert_eq!((t.widths.clone(), t.width, t.style.banded), (vec![0.3, 0.7], 0.8, true));
    let cells: Vec<String> = back.paragraphs.iter().filter(|p| p.table.is_some()).map(|p| p.plain_text()).collect();
    assert_eq!(cells, ["Name", "Value", "a", "b|c", "x", "y"]);
}

#[test]
fn text_that_looks_like_markdown_is_escaped_and_comes_back_as_text() {
    for t in ["# not a heading", "- not a list", "1. not a list", "2024) a year", "> not a quote", "*stars* and _under_ but snake_case", "a == b and ==x==", "1 < 2 & 3 > 2, &amp; stays", "costs $5 and $10", "[x] [link](y)", "back\\slash `tick`", "| pipe", "~~not struck~~", "\\pagebreak", "```", "   leading and trailing   ", "---"] {
        let f = flow(vec![para(vec![plain(t)])]);
        let md = to_markdown(&f);
        assert_eq!(fresh(&md).paragraphs[0].runs, vec![plain(t)], "{t:?} as {md:?}");
    }
}

#[test]
fn styles_next_to_punctuation_and_spaces_still_read_back() {
    for runs in [
        vec![run("bold.", bold()), plain("after")],
        vec![plain("a"), run(" spaced ", bold()), plain("b")],
        vec![run("\"quoted\"", CharStyle { italic: true, ..Default::default() }), plain("x")],
        vec![run("red", CharStyle { color: Some([255, 0, 0]), bold: true, ..Default::default() }), run("blue", CharStyle { color: Some([0, 0, 255]), bold: true, ..Default::default() })],
        vec![run("code `tick`", CharStyle { code: true, ..Default::default() })],
        vec![run("Heading text, not bold", CharStyle::default())],
    ] {
        let f = flow(vec![para(runs.clone())]);
        let md = to_markdown(&f);
        let back = fresh(&md);
        let got: String = back.paragraphs[0].runs.iter().map(|r| format!("{:?}{}", r.style, r.text)).collect();
        let want: String = runs.iter().filter(|r| !r.text.is_empty()).map(|r| format!("{:?}{}", r.style, r.text)).collect();
        // Spaces at a style's edge may move outside it; the text and the styled words stay.
        assert_eq!(back.paragraphs[0].plain_text(), f.paragraphs[0].plain_text(), "{md}");
        for r in runs.iter().filter(|r| !r.text.trim().is_empty()) {
            assert!(back.paragraphs[0].runs.iter().any(|b| b.style == r.style && b.text.trim() == r.text.trim()), "{r:?} in {md}: {got} vs {want}");
        }
    }
}

#[test]
fn a_heading_with_text_that_is_not_bold_says_so() {
    let f = flow(vec![Paragraph { runs: vec![run("Bold ", heading_style()), plain("thin")], heading_level: 2, ..Default::default() }]);
    let md = to_markdown(&f);
    assert_eq!(md, "## Bold <span style=\"font-weight:normal\">thin</span>");
    assert_eq!(fresh(&md).paragraphs[0].runs, f.paragraphs[0].runs);
}

#[test]
fn what_a_developer_types_is_read_as_the_phone_reads_it() {
    let f = fresh("## Plan\n- [ ] write *tests*\n3. three\n4. four\n> [!WARNING]\n> careful\n```py\nprint(1)\n```\n\\newpage\nend <span style=\"color:#00b050\">green</span> <mark>yellow</mark>");
    let p = &f.paragraphs;
    assert_eq!((p[0].heading_level, p[0].plain_text().as_str()), (2, "Plan"));
    assert_eq!((p[1].list, p[1].checked), (ListKind::Check, false));
    assert_eq!(p[1].runs[1], run("tests", CharStyle { italic: true, ..Default::default() }));
    assert_eq!((p[2].list, p[2].list_start, p[3].list_start), (ListKind::Ordered, Some(3), None));
    assert_eq!(p[4].quote.and_then(|q| q.kind), Some(Callout::Warning));
    assert_eq!(p[5].code_lang.as_deref(), Some("python"), "fence names as on the phone");
    assert!(p[6].break_before);
    assert_eq!(p[6].runs[1], run("green", CharStyle { color: Some([0, 0xb0, 0x50]), ..Default::default() }));
    assert_eq!(p[6].runs[3], run("yellow", CharStyle { highlight: Some(DEFAULT_HIGHLIGHT), ..Default::default() }));
}

#[test]
fn every_line_points_at_its_paragraph() {
    let f = rich();
    let lines = line_paragraphs(&f);
    assert_eq!(lines.len(), to_markdown(&f).lines().count() + usize::from(to_markdown(&f).ends_with('\n')));
    assert_eq!(lines[0], Some(0));
    assert_eq!(lines[14], None, "the code fence");
    let read = from_markdown(&to_markdown(&f), &f);
    assert_eq!(read.line_paragraphs[0], Some(0));
    assert_eq!(read.line_paragraphs[14], Some(13), "a fence: the code after it");
    assert_eq!(read.line_paragraphs[15], Some(13));
    let cell = |n: usize| read.flow.paragraphs[read.line_paragraphs[n].unwrap()].plain_text();
    assert_eq!((cell(24), cell(25), cell(26)), ("Name".into(), "Name".into(), "a".into()), "table rows: their first cell");
    // A changed table maps its rows too.
    let changed = from_markdown(&to_markdown(&f).replace("| a |", "| A |"), &f);
    assert_eq!(changed.flow.paragraphs[changed.line_paragraphs[26].unwrap()].plain_text(), "A");
}

#[test]
fn an_empty_buffer_is_one_empty_paragraph() {
    let f = fresh("");
    assert_eq!(f.paragraphs, vec![Paragraph::default()]);
}

#[test]
fn broken_or_odd_markdown_never_fails() {
    let odd = [
        "</span> closes nothing", "<span style=\"color:#zzz\">bad colour", "<mark><u>open", "**unclosed", "```\nnever closed",
        ">", "> [!NOPE]", "-", "#", "1.", "| a |", "| a | b |\n| --- |", "| --- |", "\\", "$", "$$", "==", "== x ==", "`",
        "<script>alert(1)</script>", "<br>", "&#0; &#xFFFFFF; &bogus;", "\t\tindented", "                deep", "- [x]", "- [ ]",
        "a\r\nb", "\u{E000} private use", "🎉 emoji ** ** __", "<span style=font-size:1e309pt>huge</span>", "[](<>)",
    ];
    let base = rich();
    for md in odd {
        let a = from_markdown(md, &TextFlow::default());
        assert!(!a.flow.paragraphs.is_empty(), "{md:?}");
        assert_eq!(a.line_paragraphs.len(), md.split('\n').count(), "{md:?}");
        assert!(a.line_paragraphs.iter().all(|p| p.is_some_and(|p| p < a.flow.paragraphs.len())), "{md:?}");
        let b = from_markdown(&format!("{}\n{md}", to_markdown(&base)), &base);
        assert!(b.flow.paragraphs.len() >= base.paragraphs.len(), "{md:?}");
    }
}

#[test]
fn the_cursor_in_a_line_is_found_in_its_paragraph() {
    use onecoat_viewer::markdown::offset_in_line;
    // Byte column in the Markdown line -> characters of the paragraph's text before it.
    assert_eq!(offset_in_line("# Title", 2), 0, "right after the heading marks");
    assert_eq!(offset_in_line("# Title", 4), 2);
    assert_eq!(offset_in_line("- **bold** text", 9), 4, "inside the markers: the text before");
    assert_eq!(offset_in_line("Grüße", 3), 2, "bytes are not characters");
    assert_eq!(offset_in_line("Grüße", 99), 5, "past the end: the end");
    assert_eq!(offset_in_line("", 0), 0);
}
