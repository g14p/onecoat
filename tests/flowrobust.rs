//! A note's flow.xml may arrive damaged (half-synced), strange or hostile. Reading, laying out,
//! drawing and typing into whatever comes out of it must never crash or hang.

use onecoat_viewer::flow::{self, TextFlow};
use onecoat_viewer::flowlayout::{layout, LayoutOptions, PageBox};
use onecoat_viewer::flowtype::{FlowTyping, Key};
use std::time::{Duration, Instant};

const A4: PageBox = PageBox { width: 1240.0, height: 1754.0 };

fn fonts() -> &'static onecoat_viewer::flowfonts::Fonts {
    onecoat_viewer::flowview::shared_fonts()
}

/// Everything the window does with a flow: lay it out, paint every page, click and type.
fn use_it(f: TextFlow, pages: &[PageBox]) {
    let frame = layout(&f, pages, 150, fonts(), &LayoutOptions::default());
    for pi in 0..frame.pages.len() {
        for p in onecoat_viewer::flowpaint::paint_page(&frame, pi, None, true) {
            let _ = format!("{p:?}");
        }
    }
    let mut t = FlowTyping::new(f);
    t.click(&frame, fonts(), 0, 400.0, 300.0, false);
    t.type_text("x y");
    t.key(&frame, Key::Enter, false);
    t.key(&frame, Key::Backspace, false);
    let again = layout(&t.flow, pages, 150, fonts(), &LayoutOptions::default());
    assert!(again.lines().all(|(_, l)| l.top.is_finite() && l.bottom.is_finite() && l.xs.iter().all(|x| x.is_finite())));
    let _ = flow::write(&t.flow);
}

fn sample() -> Vec<u8> {
    let note = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/rich.xnote")).ok();
    if let Some(n) = note {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(n)).unwrap();
        let mut s = Vec::new();
        std::io::Read::read_to_end(&mut z.by_name("flow.xml").unwrap(), &mut s).unwrap();
        return s;
    }
    let ps = (0..20).map(|i| flow::Paragraph { runs: vec![flow::Run { text: format!("line {i} with  two  spaces\tand a tab"), style: flow::CharStyle { bold: i % 2 == 0, ..Default::default() } }], indent: i % 4, list: if i % 3 == 0 { flow::ListKind::Bullet } else { flow::ListKind::None }, ..Default::default() }).collect();
    flow::write(&TextFlow { paragraphs: ps, ..TextFlow::default() })
}

#[test]
fn every_truncation_of_a_flow_reads_without_crashing() {
    let full = sample();
    let t = Instant::now();
    for cut in (0..full.len()).step_by(7) {
        use_it(flow::read(&full[..cut]), &[A4, A4]);
    }
    assert!(t.elapsed() < Duration::from_secs(120));
}

#[test]
fn random_damage_never_crashes() {
    let full = sample();
    let mut seed = 0x1234_5678_9abc_def0u64;
    for _ in 0..300 {
        let mut b = full.clone();
        for _ in 0..8 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let i = (seed as usize) % b.len();
            b[i] = (seed >> 32) as u8;
        }
        use_it(flow::read(&b), &[A4]);
    }
}

#[test]
fn deep_nesting_is_cut_off_not_a_stack_overflow() {
    // Run on a small stack, as a worker thread would have.
    let h = std::thread::Builder::new().stack_size(2 << 20).spawn(|| {
        for depth in [300usize, 5_000, 200_000] {
            let mut x = String::from("<office:document-content><office:body><office:text>");
            x.push_str(&"<text:list><text:list-item>".repeat(depth));
            x.push_str("<text:p>deep</text:p>");
            x.push_str(&"</text:list-item></text:list>".repeat(depth));
            x.push_str("</office:text></office:body></office:document-content>");
            let f = flow::read(x.as_bytes());
            use_it(f, &[A4]);
        }
    });
    h.unwrap().join().expect("no crash");
}

#[test]
fn entities_are_not_expanded() {
    // The "billion laughs": a few hundred bytes that would expand to gigabytes.
    let x = r#"<?xml version="1.0"?><!DOCTYPE l [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;"><!ENTITY c "&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;"><!ENTITY d "&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;"><!ENTITY e "&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;"><!ENTITY f "&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;"><!ENTITY g "&f;&f;&f;&f;&f;&f;&f;&f;&f;&f;"><!ENTITY h "&g;&g;&g;&g;&g;&g;&g;&g;&g;&g;">]><office:document-content><office:body><office:text><text:p>&h;</text:p></office:text></office:body></office:document-content>"#;
    let t = Instant::now();
    let f = flow::read(x.as_bytes());
    assert!(t.elapsed() < Duration::from_secs(2));
    let len: usize = f.paragraphs.iter().map(|p| p.plain_text().len()).sum();
    assert!(len < 1000, "{len} characters: an entity was expanded");
}

#[test]
fn huge_counts_and_odd_values_stay_bounded() {
    let x = r##"<office:document-content margin-left-mm="-1e300" margin-right-mm="NaN" margin-top-mm="1e9"><office:automatic-styles><style:style style:name="P1" style:family="paragraph"><style:paragraph-properties fo:margin-left="99999999in"/></style:style><style:style style:name="T1" style:family="text"><style:text-properties fo:font-size="1e30pt" fo:color="#zzzzzz"/></style:style></office:automatic-styles><office:body><office:text><text:p text:style-name="P1"><text:span text:style-name="T1">big<text:s text:c="999999999999"/>end</text:span></text:p><text:h text:outline-level="-5">h</text:h><text:h text:outline-level="99999">h</text:h></office:text></office:body></office:document-content>"##;
    let t = Instant::now();
    let f = flow::read(x.as_bytes());
    let chars: usize = f.paragraphs.iter().map(|p| p.plain_text().chars().count()).sum();
    assert!(chars <= 200_000, "{chars} characters");
    use_it(f, &[A4]);
    assert!(t.elapsed() < Duration::from_secs(60), "{:?}", t.elapsed());
}

#[test]
fn invalid_utf8_and_binary_garbage_read_as_nothing_or_something() {
    for b in [&[0xff, 0xfe, 0x00, 0x3c][..], b"<a>\xc3\x28</a>", b"\x00\x00\x00", b"<<<<>>>>", b"<office:document-content>", b""] {
        use_it(flow::read(b), &[A4]);
    }
}

#[test]
fn strange_page_sizes_lay_out() {
    let f = flow::read(&sample());
    for pages in [vec![PageBox { width: 1.0, height: 1.0 }], vec![PageBox { width: 100_000.0, height: 50.0 }], vec![PageBox { width: 50.0, height: 100_000.0 }], vec![PageBox { width: 0.0, height: 0.0 }], vec![]] {
        let t = Instant::now();
        let frame = layout(&f, &pages, 150, fonts(), &LayoutOptions::default());
        assert!(frame.lines().all(|(_, l)| l.top.is_finite() && l.xs.iter().all(|x| x.is_finite())));
        assert!(t.elapsed() < Duration::from_secs(30), "{pages:?}: {:?}", t.elapsed());
        if !pages.is_empty() {
            use_it(f.clone(), &pages);
        }
    }
}
