//! Page markers at the top of a note (INTENTIONS 128): their order, the overflow, the bend.
use onecoat_viewer::markers::{bend, row, Kind, SLOT};

#[test]
fn order_is_plus_overflow_own_pen_eye_from_left_to_right() {
    let (r, over) = row(2, true, true, 20.0 * SLOT);
    assert_eq!(r, vec![Kind::Plus, Kind::Own(0), Kind::Own(1), Kind::Edit, Kind::View]);
    assert!(over.is_empty());
    let (r, _) = row(0, true, true, 20.0 * SLOT);
    assert_eq!(r, vec![Kind::Plus, Kind::Edit, Kind::View]);
    let (r, _) = row(0, false, false, 20.0 * SLOT);
    assert_eq!(r, vec![Kind::Plus]);
}

#[test]
fn markers_that_do_not_fit_go_into_the_list() {
    // Room for 6: plus, eye, pen, the "+N" and two own markers.
    let (r, over) = row(5, true, true, 6.0 * SLOT);
    assert_eq!(r, vec![Kind::Plus, Kind::More(3), Kind::Own(0), Kind::Own(1), Kind::Edit, Kind::View]);
    assert_eq!(over, vec![2, 3, 4]);
    // Exactly enough room: no "+N".
    let (r, over) = row(3, true, true, 6.0 * SLOT);
    assert_eq!(r.len(), 6);
    assert!(over.is_empty() && !r.iter().any(|k| matches!(k, Kind::More(_))));
    // Hardly any room: plus, "+N", pen and eye stay.
    let (r, over) = row(2, true, true, 1.0);
    assert_eq!(r, vec![Kind::Plus, Kind::More(2), Kind::Edit, Kind::View]);
    assert_eq!(over, vec![0, 1]);
}

#[test]
fn the_bend_follows_the_owners_cubic() {
    // x(y) = 0.04 y^2 - 0.001 y^3 on y = 0..10, scaled to the free length.
    let l = 52.0;
    assert_eq!(bend(0.0, l, 1.0), 0.0);
    assert!((bend(l, l, 1.0) - 0.3 * l).abs() < 1e-3, "the tip");
    // Upright at the page edge, slope 1/2 (tangent (1,2)) at the top.
    let h = 1e-3;
    assert!(bend(h, l, 1.0) / h < 1e-2);
    let top = (bend(l, l, 1.0) - bend(l - h, l, 1.0)) / h;
    assert!((top - 0.5).abs() < 1e-2, "{top}");
    // Half hovered, half the bend; never below the page edge.
    assert!((bend(l, l, 0.5) - 0.15 * l).abs() < 1e-3);
    assert_eq!(bend(-5.0, l, 1.0), 0.0);
}

use onecoat_viewer::markers::{first_paper_top, parts, stand, FOOT, FREE};

/// The line between a marker's foot (on the page) and its free part is the page's top edge.
fn assert_on_edge(page_top: f32) {
    let (free, foot) = parts(page_top);
    assert_eq!(free[1], page_top, "free part ends on the page edge");
    assert_eq!(foot[0], page_top, "foot starts on the page edge");
    assert_eq!(free[1] - free[0], FREE);
    assert_eq!(foot[1] - foot[0], FOOT);
}

#[test]
fn the_foot_border_is_the_top_edge_of_the_white_page() {
    for t in [100.0, 101.5, 154.0, 194.0, 333.3, 790.0] {
        let y = stand(t, 100.0).unwrap();
        assert_eq!(y, t, "never pushed down or moved to another page");
        assert_on_edge(y);
    }
}

/// Owner: "Regardless of how i scroll the upper border of the first page of a note should align
/// with the overlap no overlap border of a marker."
#[test]
fn however_the_note_is_scrolled_or_zoomed_the_markers_stand_on_the_first_pages_top_edge() {
    let area_top = 98.0;
    for zoom in [0.5_f32, 1.0, 1.1, 2.0] {
        let mut offset = -40.0;
        while offset < 3000.0 {
            // Where the app draws the first page's white paper, and where the markers stand.
            let paper = first_paper_top(area_top, offset, zoom);
            assert_eq!(paper, area_top - offset + 96.0 * zoom);
            match stand(paper, area_top) {
                Some(y) => {
                    assert_eq!(y, paper, "zoom {zoom}, offset {offset}");
                    assert_on_edge(y);
                }
                // Gone only once the foot has scrolled out of the pane above, with the page edge.
                None => assert!(paper + FOOT <= area_top, "zoom {zoom}, offset {offset}"),
            }
            offset += 7.25;
        }
    }
}
