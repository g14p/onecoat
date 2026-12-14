//! The flow (a note's flowing rich text) read from and written to `flow.xml`, as the xnotes app
//! does (`FlowXml.kt`): ODF text markup with `xnotes:*` extras. These are the app's own FlowXml
//! tests ported, plus golden files showing OneCoat writes byte for byte what the phone writes.

use onecoat_viewer::flow::*;

fn run(text: &str, style: CharStyle) -> Run {
    Run { text: text.into(), style }
}

fn plain(text: &str) -> Run {
    run(text, CharStyle::default())
}

fn para(runs: Vec<Run>) -> Paragraph {
    Paragraph { runs, ..Default::default() }
}

/// Written, and checked that everything written is known (else a note OneCoat wrote would lock
/// its own flow, [foreign]).
fn written(flow: &TextFlow) -> Vec<u8> {
    let b = write(flow);
    assert!(foreign(&b).is_empty(), "OneCoat wrote elements it does not know: {:?}", foreign(&b));
    b
}

fn round_trip(flow: &TextFlow) -> TextFlow {
    read(&written(flow))
}

fn xml(flow: &TextFlow) -> String {
    String::from_utf8(written(flow)).unwrap()
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:xnotes=\"urn:xnotes:flow:1.0\" office:version=\"1.2\" xnotes:margin-left-mm=\"20.0\" xnotes:margin-top-mm=\"20.0\" xnotes:margin-right-mm=\"20.0\" xnotes:margin-bottom-mm=\"20.0\" xnotes:default-face=\"sans\" xnotes:default-size-pt=\"12.0\">\n";

#[test]
fn a_plain_paragraph_is_written_exactly_as_the_phone_writes_it() {
    let mut flow = TextFlow::default();
    flow.paragraphs.push(para(vec![plain("just words")]));
    let want = format!("{HEAD} <office:automatic-styles>\n </office:automatic-styles>\n <office:body>\n  <office:text>\n   <text:p>just words</text:p>\n  </office:text>\n </office:body>\n</office:document-content>\n");
    assert_eq!(xml(&flow), want);
}

#[test]
fn styles_spans_lists_and_spaces_are_written_exactly_as_the_phone_writes_them() {
    let mut flow = TextFlow::default();
    flow.paragraphs.push(para(vec![plain("a "), run("b", CharStyle { bold: true, ..Default::default() })]));
    flow.paragraphs.push(Paragraph { runs: vec![plain("x")], list: ListKind::Bullet, ..Default::default() });
    let want = format!(
        "{HEAD} <office:automatic-styles>\n  <style:style style:name=\"T1\" style:family=\"text\">\n   <style:text-properties fo:font-weight=\"bold\"/>\n  </style:style>\n </office:automatic-styles>\n <office:body>\n  <office:text>\n   <text:p>a<text:s text:c=\"1\"/><text:span text:style-name=\"T1\">b</text:span></text:p>\n   <text:list xnotes:list=\"bullet\">\n    <text:list-item>\n     <text:p xnotes:list=\"bullet\">x</text:p>\n    </text:list-item>\n   </text:list>\n  </office:text>\n </office:body>\n</office:document-content>\n"
    );
    assert_eq!(xml(&flow), want);
}

#[test]
fn everything_round_trips() {
    let mut flow = TextFlow {
        margins: Margins { left_mm: 15.0, top_mm: 12.5, right_mm: 15.0, bottom_mm: 10.0 },
        default_face: "serif".into(),
        default_size_pt: 14.0,
        default_color: Some([10, 20, 30]),
        mono_face: "JetBrains Mono".into(),
        ..Default::default()
    };
    flow.paragraphs.push(Paragraph {
        runs: vec![
            plain("plain "),
            run("bold red", CharStyle { bold: true, color: Some([255, 0, 0]), ..Default::default() }),
            run(" tail", CharStyle { italic: true, underline: true, strike: true, size_pt: Some(18.0), ..Default::default() }),
            run(" named", CharStyle { face: Some("Playfair Display".into()), ..Default::default() }),
        ],
        align: Align::Justify,
        ..Default::default()
    });
    flow.paragraphs.push(Paragraph { runs: vec![plain("todo item")], indent: 2, list: ListKind::Check, checked: true, ..Default::default() });
    flow.paragraphs.push(Paragraph { runs: vec![plain("second")], list: ListKind::Check, ..Default::default() });
    flow.paragraphs.push(Paragraph { runs: vec![plain("numbered")], list: ListKind::Ordered, ..Default::default() });
    flow.paragraphs.push(Paragraph::default());
    flow.paragraphs.push(Paragraph {
        runs: vec![run("    if (x)\treturn", CharStyle { code: true, highlight: Some([40, 40, 40]), ..Default::default() })],
        code_lang: Some("kotlin".into()),
        ..Default::default()
    });
    let back = round_trip(&flow);
    assert_eq!(back.margins, flow.margins);
    assert_eq!(back.default_face, "serif");
    assert_eq!(back.mono_face, "JetBrains Mono");
    assert_eq!(back.default_size_pt, 14.0);
    assert_eq!(back.default_color, Some([10, 20, 30]));
    assert_eq!(back.plain_text(), flow.plain_text());
    assert_eq!(back.paragraphs, flow.paragraphs, "every paragraph and run, styles and all");
}

#[test]
fn the_legacy_near_white_default_colour_reads_as_automatic() {
    assert_eq!(round_trip(&TextFlow::default()).default_color, None);
    let legacy = TextFlow { default_color: Some(DEFAULT_COLOR), ..Default::default() };
    assert_eq!(round_trip(&legacy).default_color, None);
}

#[test]
fn spaces_and_tabs_survive_the_odf_encoding() {
    let mut flow = TextFlow::default();
    flow.paragraphs.push(para(vec![plain("  lead, three   in, trail  ")]));
    flow.paragraphs.push(para(vec![plain("\t\ttabs\tinside")]));
    flow.paragraphs.push(para(vec![plain("<&> \"quoted\"")]));
    assert_eq!(round_trip(&flow).plain_text(), flow.plain_text());
}

#[test]
fn plain_content_stays_unstyled_in_the_markup() {
    let mut flow = TextFlow::default();
    flow.paragraphs.push(para(vec![plain("just words")]));
    let x = xml(&flow);
    assert!(!x.contains("<text:span"));
    assert!(!x.contains("<style:style"));
}

#[test]
fn malformed_and_foreign_content_is_forgiven() {
    let mut untouched = TextFlow::default();
    assert!(!read_into(&mut untouched, b"not xml at all"));
    assert!(untouched.is_empty());
    assert!(read(b"<a><b></a>").is_empty(), "mismatched tags: malformed");

    let exotic = r#"<?xml version="1.0"?>
<!-- a comment -->
<office:document-content xmlns:office="urn:o" xmlns:text="urn:t" xmlns:future="urn:f"
    xnotes:margin-left-mm="7" xmlns:xnotes="urn:xnotes:flow:1.0">
  <future:mystery>outside the body, ignored</future:mystery>
  <office:body><office:text>
    <text:p future:attr="x">hi<future:inline> there</future:inline><![CDATA[ & <more>]]> &#228;&#x2713;&apos;</text:p>
  </office:text></office:body>
</office:document-content>"#;
    let flow = read(exotic.as_bytes());
    assert_eq!(flow.margins.left_mm, 7.0);
    assert_eq!(flow.paragraphs.len(), 1);
    assert_eq!(flow.paragraphs[0].plain_text(), "hi there & <more> ä✓'");
    assert_eq!(foreign(exotic.as_bytes()), vec!["mystery".to_string(), "inline".to_string()], "so it is read, never rewritten");
}

#[test]
fn the_empty_flow_of_a_real_bundle_reads_as_empty() {
    // tests/fixtures/preserve.xnote carries this flow.xml.
    let f = std::fs::File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/preserve.xnote")).unwrap();
    let mut z = zip::ZipArchive::new(f).unwrap();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut z.by_name(ENTRY_NAME).unwrap(), &mut bytes).unwrap();
    let flow = read(&bytes);
    assert!(flow.is_empty());
    assert!(foreign(&bytes).is_empty(), "the phone's own flow is editable");
}

#[test]
fn a_heading_round_trips_its_level_and_writes_its_size_for_older_readers() {
    let mut flow = TextFlow::default();
    flow.paragraphs.push(Paragraph { runs: vec![run("Title", heading_style())], heading_level: 2, ..Default::default() });
    let x = xml(&flow);
    assert!(x.contains("xnotes:heading=\"2\""));
    assert!(x.contains("fo:font-size=\"21.0pt\""), "12 pt × 1.75");
    let back = round_trip(&flow);
    assert_eq!(back.paragraphs[0].heading_level, 2);
    assert_eq!(back.paragraphs[0].runs[0].style, heading_style());
}

#[test]
fn a_heading_sized_from_an_older_base_follows_the_base_once_read() {
    let mut flow = TextFlow::default();
    flow.paragraphs.push(Paragraph { runs: vec![run("Title", CharStyle { bold: true, size_pt: Some(36.0), ..Default::default() })], heading_level: 1, ..Default::default() });
    let back = round_trip(&flow);
    let p = &back.paragraphs[0];
    assert_eq!(p.runs[0].style.size_pt, None);
    assert_eq!(p.text_size_pt(&back), 24.0);
}

#[test]
fn body_text_writes_no_heading_and_an_out_of_range_heading_clamps() {
    let mut flow = TextFlow::default();
    flow.paragraphs.push(para(vec![plain("body")]));
    assert!(!xml(&flow).contains("xnotes:heading"));
    flow.paragraphs[0].heading_level = 2;
    let x = xml(&flow).replace("xnotes:heading=\"2\"", "xnotes:heading=\"99\"");
    assert_eq!(read(x.as_bytes()).paragraphs[0].heading_level, 6);
}

#[test]
fn a_formula_survives_as_its_latex() {
    let mut flow = TextFlow::default();
    flow.paragraphs.push(para(vec![plain("mass is "), run("E=mc^2", CharStyle { math: true, ..Default::default() }), plain(".")]));
    let back = round_trip(&flow);
    let runs = &back.paragraphs[0].runs;
    assert_eq!(runs.iter().find(|r| r.style.math).unwrap().text, "E=mc^2");
    assert_eq!(back.plain_text(), "mass is E=mc^2.");
    assert!(!runs[0].style.math && !runs[2].style.math);
    let mut p = TextFlow::default();
    p.paragraphs.push(para(vec![plain("plain")]));
    assert!(!xml(&p).contains("xnotes:math"));
}

#[test]
fn rules_page_breaks_and_list_starts_round_trip() {
    let mut flow = TextFlow::default();
    flow.paragraphs.push(para(vec![plain("a")]));
    flow.paragraphs.push(Paragraph { rule: true, ..Default::default() });
    flow.paragraphs.push(Paragraph { runs: vec![plain("b")], indent: 1, break_before: true, break_to_page: Some(4), ..Default::default() });
    flow.paragraphs.push(Paragraph { runs: vec![plain("c")], break_to_page: Some(7), ..Default::default() });
    flow.paragraphs.push(Paragraph { runs: vec![plain("d")], list: ListKind::Ordered, list_start: Some(4), ..Default::default() });
    flow.paragraphs.push(Paragraph { runs: vec![plain("e")], list: ListKind::Ordered, ..Default::default() });
    let x = xml(&flow);
    assert_eq!(x.matches("xnotes:rule").count(), 1);
    assert!(x.contains("fo:break-before=\"page\""));
    assert!(x.contains("xnotes:break-page=\"4\"") && !x.contains("xnotes:break-page=\"7\""));
    assert!(x.contains("text:start-value=\"4\""));
    let back = round_trip(&flow).paragraphs;
    assert!(!back[0].rule && back[1].rule);
    assert!(back[2].break_before && back[2].indent == 1 && back[2].break_to_page == Some(4));
    assert_eq!(back[3].break_to_page, None);
    assert_eq!((back[4].list_start, back[5].list_start), (Some(4), None));
}

#[test]
fn a_link_round_trips_as_odf_text_a() {
    let link = Some("https://a.org/?x=1&y=2".to_string());
    let mut flow = TextFlow::default();
    flow.paragraphs.push(para(vec![
        plain("go "),
        run("bold", CharStyle { bold: true, link: link.clone(), ..Default::default() }),
        run(" on", CharStyle { link: link.clone(), ..Default::default() }),
        plain(" end"),
    ]));
    let x = xml(&flow);
    assert_eq!(x.matches("<text:a ").count(), 1);
    assert!(x.contains("xlink:href=\"https://a.org/?x=1&amp;y=2\""));
    let runs = &round_trip(&flow).paragraphs[0].runs;
    assert_eq!(runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["go ", "bold", " on", " end"]);
    assert_eq!(runs.iter().map(|r| r.style.link.clone()).collect::<Vec<_>>(), [None, link.clone(), link, None]);
    assert!(runs[1].style.bold);
    let mut p = TextFlow::default();
    p.paragraphs.push(para(vec![plain("a")]));
    assert!(!xml(&p).contains("xlink"));
}

#[test]
fn quotes_and_callouts_round_trip_as_containers() {
    let note = Some(Quote { id: 1, kind: Some(Callout::Note) });
    let other = Some(Quote { id: 2, kind: Some(Callout::Note) });
    let bare = Some(Quote { id: 3, kind: None });
    let mut flow = TextFlow::default();
    flow.paragraphs.push(Paragraph { runs: vec![plain("a")], quote: note, ..Default::default() });
    flow.paragraphs.push(Paragraph { runs: vec![plain("b")], list: ListKind::Bullet, quote: note, ..Default::default() });
    flow.paragraphs.push(Paragraph { runs: vec![plain("c")], quote: other, ..Default::default() });
    flow.paragraphs.push(para(vec![plain("d")]));
    flow.paragraphs.push(Paragraph { runs: vec![plain("e")], quote: bare, ..Default::default() });
    assert!(xml(&flow).contains("xnotes:callout=\"note\""));
    let back = round_trip(&flow).paragraphs;
    assert!(back[0].quote.is_some() && back[0].quote == back[1].quote, "one container");
    assert!(back[2].quote.is_some() && back[2].quote != back[1].quote, "two callouts of a kind side by side stay two");
    assert_eq!(back[2].quote.unwrap().kind, Some(Callout::Note));
    assert_eq!(back[3].quote, None);
    assert_eq!(back[4].quote.unwrap().kind, None);
}

fn cell(text: &str, table: usize, start: bool) -> Paragraph {
    Paragraph { runs: if text.is_empty() { vec![] } else { vec![plain(text)] }, table: Some(table), cell_start: start, ..Default::default() }
}

#[test]
fn tables_round_trip_with_their_look_and_geometry() {
    let style = TableStyle { padding_pt: 6.0, line_color: Some([10, 20, 30]), line_width_pt: 1.5, borders: Borders::Horizontal, header_row: true, banded: true, tint: Some([200, 100, 50]) };
    let mut flow = TextFlow { tables: vec![FlowTable { widths: vec![0.25, 0.75], min_heights: vec![0.0, 30.0], style, width: FULL_WIDTH }], ..Default::default() };
    flow.paragraphs.push(para(vec![plain("intro")]));
    flow.paragraphs.push(Paragraph { runs: vec![run("Name", CharStyle { italic: true, ..Default::default() })], table: Some(0), cell_start: true, ..Default::default() });
    flow.paragraphs.push(Paragraph { align: Align::Center, ..cell("Notes", 0, true) });
    flow.paragraphs.push(cell("Ada", 0, true));
    flow.paragraphs.push(cell("line one", 0, true));
    flow.paragraphs.push(cell("line two", 0, false));
    flow.paragraphs.push(para(vec![plain("outro")]));
    let back = round_trip(&flow);
    let texts = |f: &TextFlow| f.paragraphs.iter().map(|p| p.plain_text()).collect::<Vec<_>>();
    assert_eq!(texts(&back), texts(&flow));
    let blocks = back.table_blocks();
    assert_eq!(blocks.len(), 1);
    let b = &blocks[0];
    assert_eq!((b.rows(), b.cols), (2, 2));
    assert_eq!((b.cell_first_para(1, 1), b.cell_last_para(1, 1)), (4, 5));
    let t = &back.tables[b.table];
    assert_eq!(t.style, style);
    assert!((t.widths[0] - 0.25).abs() < 1e-4);
    assert_eq!(t.min_heights, vec![0.0, 30.0]);
    assert!(back.paragraphs[1].runs[0].style.italic);
    assert_eq!(back.paragraphs[2].align, Align::Center);
    assert_eq!(back.paragraphs.last().unwrap().table, None);
}

#[test]
fn a_narrowed_table_keeps_its_width_and_a_full_one_writes_no_table_style() {
    for (width, written) in [(0.625, Some("style:rel-width=\"62.5%\"")), (FULL_WIDTH, None)] {
        let mut flow = TextFlow { tables: vec![FlowTable { widths: vec![0.5, 0.5], min_heights: vec![0.0], style: TableStyle::default(), width }], ..Default::default() };
        flow.paragraphs.push(para(vec![plain("intro")]));
        flow.paragraphs.push(cell("a", 0, true));
        flow.paragraphs.push(cell("b", 0, true));
        flow.paragraphs.push(para(vec![plain("outro")]));
        let x = xml(&flow);
        match written {
            Some(w) => assert!(x.contains(w)),
            None => assert!(!x.contains("rel-width")),
        }
        assert!(x.contains("xmlns:table"));
        let back = round_trip(&flow);
        assert!((back.tables[back.table_blocks()[0].table].width - width).abs() < 1e-9);
    }
    let mut plain_flow = TextFlow::default();
    plain_flow.paragraphs.push(para(vec![plain("x")]));
    assert!(!xml(&plain_flow).contains("xmlns:table"), "the table namespace only with tables");
}

#[test]
fn foreign_odf_tables_are_read_forgivingly() {
    let odf = r#"<?xml version="1.0"?>
<office:document-content xmlns:office="urn:o" xmlns:text="urn:t" xmlns:table="urn:tb">
  <office:body><office:text>
    <table:table>
      <table:table-column table:number-columns-repeated="3"/>
      <table:table-header-rows>
        <table:table-row><table:table-cell><text:p>A</text:p></table:table-cell>
          <table:table-cell table:number-columns-repeated="2"><text:p>B</text:p></table:table-cell>
        </table:table-row>
      </table:table-header-rows>
      <table:table-row><table:table-cell><text:p>C</text:p></table:table-cell></table:table-row>
    </table:table>
  </office:text></office:body>
</office:document-content>"#;
    let flow = read(odf.as_bytes());
    let blocks = flow.table_blocks();
    let b = &blocks[0];
    assert_eq!((b.cols, b.rows()), (3, 2));
    assert!(flow.tables[b.table].style.header_row);
    assert_eq!(flow.paragraphs.iter().map(|p| p.plain_text()).collect::<Vec<_>>(), ["", "A", "B", "B", "C", "", "", ""]);
}

#[test]
fn written_files_read_back_and_write_the_same_bytes_again() {
    // A stable dialect: what OneCoat writes, read and written again, is unchanged.
    let mut flow = TextFlow { tables: vec![FlowTable { widths: vec![0.3, 0.7], min_heights: vec![0.0], style: TableStyle { header_row: true, ..Default::default() }, width: 0.8 }], ..Default::default() };
    flow.paragraphs.push(Paragraph { runs: vec![run("Head", heading_style())], heading_level: 1, ..Default::default() });
    flow.paragraphs.push(Paragraph { runs: vec![plain("q")], quote: Some(Quote { id: 9, kind: Some(Callout::Tip) }), ..Default::default() });
    flow.paragraphs.push(cell("x", 0, true));
    flow.paragraphs.push(cell("y", 0, true));
    flow.paragraphs.push(Paragraph { runs: vec![plain("1")], list: ListKind::Ordered, list_start: Some(3), ..Default::default() });
    let once = written(&read(&written(&flow)));
    assert_eq!(write(&read(&once)), once);
}
