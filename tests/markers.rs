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

use onecoat_viewer::markers::{anchor, parts, FOOT, FREE};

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
    // Page tops on screen; the pane from 100 to 800.
    let tops = [194.0, 1300.0, 2400.0];
    // The page in view shows its top: the markers stand exactly on it.
    let (i, y) = anchor(&tops, 0, 100.0, 800.0).unwrap();
    assert_eq!((i, y), (0, 194.0));
    assert_on_edge(y);
    // Close under the pane's top: still exactly on the edge, never pushed down.
    let (_, y) = anchor(&[110.0, 1200.0], 0, 100.0, 800.0).unwrap();
    assert_eq!(y, 110.0);
    assert_on_edge(y);
    for t in [100.0, 101.5, 333.3, 799.0 - FOOT] {
        let (_, y) = anchor(&[t], 0, 100.0, 800.0).unwrap();
        assert_eq!(y, t);
        assert_on_edge(y);
    }
}

#[test]
fn scrolled_past_the_page_top_they_move_to_the_next_visible_top_or_hide() {
    // Page 0's top is above the pane, page 1's top is in view: on page 1's edge.
    let (i, y) = anchor(&[-500.0, 600.0, 1700.0], 0, 100.0, 800.0).unwrap();
    assert_eq!((i, y), (1, 600.0));
    assert_on_edge(y);
    // The current page is 1 but its top is gone; page 2's is not in view either: hidden.
    assert_eq!(anchor(&[-1600.0, -500.0, 900.0], 1, 100.0, 800.0), None);
    // In the middle of one tall page: no edge to stand on, hidden.
    assert_eq!(anchor(&[-300.0], 0, 100.0, 800.0), None);
    // A top so low that the foot would leave the pane: hidden.
    assert_eq!(anchor(&[-900.0, 795.0], 0, 100.0, 800.0), None);
}
