//! Links in an imported PDF (INTENTIONS 127): web addresses and jumps to other pages are read
//! with their boxes.

use onecoat_viewer::pdf::{LinkTarget, PdfDoc};

/// A two-page PDF (200 × 100 pt each) whose first page has three links: a web address, a jump to
/// page 2 and a named destination "two" pointing at page 2.
fn pdf() -> Vec<u8> {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R /Dests << /two [4 0 R /Fit] >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [5 0 R 6 0 R 7 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 80 60 90] /A << /S /URI /URI (https://example.org/x) >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 10 60 20] /Dest [4 0 R /XYZ 0 100 0] >>",
        "<< /Type /Annot /Subtype /Link /Rect [100 10 150 20] /A << /S /GoTo /D (two) >> >>",
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for o in offs {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).bytes());
    out
}

#[test]
fn links_are_read_with_their_targets_and_boxes() {
    let d = PdfDoc::open(pdf()).unwrap();
    let links = d.page_links(0);
    assert_eq!(links.len(), 3, "{links:?}");
    assert_eq!(links[0].target, LinkTarget::Web("https://example.org/x".into()));
    // x 10..60 of 200, y 80..90 from the bottom of 100: 0.1..0.2 from the top.
    let r = links[0].rect;
    assert!((r[0] - 0.05).abs() < 1e-6 && (r[2] - 0.3).abs() < 1e-6, "{r:?}");
    assert!((r[1] - 0.1).abs() < 1e-6 && (r[3] - 0.2).abs() < 1e-6, "{r:?}");
    assert_eq!(links[1].target, LinkTarget::Page(1));
    assert_eq!(links[2].target, LinkTarget::Page(1), "a named destination");
    assert!(d.page_links(1).is_empty());
    assert!(d.page_links(7).is_empty());
}

/// Only web and mail addresses go to the browser: a PDF cannot make OneCoat open a file or run a
/// script through a link.
#[test]
fn only_web_addresses_are_opened() {
    for bad in ["file:///etc/passwd", "javascript:alert(1)", "/usr/bin/xterm", "smb://host/share", "https://a\nb"] {
        let e = onecoat_viewer::platform::open_url(bad).unwrap_err();
        assert!(e.starts_with("not a web address"), "{bad}: {e}");
    }
}
