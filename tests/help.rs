//! The help pages (F1) say how to use what OneCoat does.

use onecoat_viewer::help::PAGES;

#[test]
fn the_help_has_pages_and_tells_the_flow_shortcuts() {
    assert!(PAGES.len() >= 3 && PAGES.iter().all(|p| !p.title.is_empty() && !p.paragraphs.is_empty()));
    let all: String = PAGES.iter().flat_map(|p| p.paragraphs.iter().copied()).collect::<Vec<_>>().join(" ");
    for k in ["Ctrl+B", "Ctrl+1", "Ctrl+K", "Ctrl+U", "triple click", "Ctrl as you let go", "Ctrl+,"] {
        assert!(all.contains(k), "help tells {k}");
    }
}
