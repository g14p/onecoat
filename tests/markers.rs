//! Page markers at the top of a note (INTENTIONS 128): their order, the overflow, the bend.
use onecoat_viewer::markers::{bend, room, row, Kind, GAP, SLOT};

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

use onecoat_viewer::markers::{between, Kind as K, W as WIDTH};

/// Owner: "also show them between pages in a reduced version" (sketch: small tabs in the grey
/// gap, the eye on the right, the pen left of it).
#[test]
fn reduced_markers_sit_inside_every_gap_between_pages_right_aligned_eye_last() {
    // Three papers on screen as [top, bottom]; the top row's right end at 900; gaps of 28 px.
    let papers = [[100.0, 1000.0], [1028.0, 1928.0], [1956.0, 2856.0]];
    let kinds = [K::Plus, K::Own(0), K::Edit, K::View];
    let rows = between(&papers, 900.0, &kinds);
    assert_eq!(rows.len(), 2, "one row per gap");
    for (g, row) in rows.iter().enumerate() {
        let (above, below) = (papers[g][1], papers[g + 1][0]);
        // A small plus first (owner: a new marker for the page below this gap), then the rest in
        // their order, the eye on the far right.
        let order: Vec<K> = row.iter().map(|(k, _)| *k).collect();
        assert_eq!(order, vec![K::Plus, K::Own(0), K::Edit, K::View]);
        let mut last_right = f32::MIN;
        for (_, [x0, y0, x1, y1]) in row {
            // Owner: they fill the gap exactly, so both papers seem to lie over the marker.
            assert_eq!((*y0, *y1), (above, below), "from the paper above to the paper below");
            assert_eq!(x1 - x0, WIDTH, "as wide as on the first page (owner)");
            assert!(*x0 > last_right, "left to right, not overlapping");
            last_right = *x1;
        }
        assert_eq!(last_right, 900.0, "in the columns of the markers on the first page");
        let xs: Vec<f32> = row.iter().map(|(_, r)| r[0]).collect();
        assert!(xs.windows(2).all(|w| (w[1] - w[0] - onecoat_viewer::markers::SLOT).abs() < 1e-3), "same spacing as on top: {xs:?}");
    }
    // One page: no gap, no row. No markers yet: the plus alone, so one can be made on any page.
    assert!(between(&papers[..1], 900.0, &kinds).is_empty());
    let only: Vec<Vec<K>> = between(&papers, 900.0, &[K::Plus]).iter().map(|r| r.iter().map(|(k, _)| *k).collect()).collect();
    assert_eq!(only, vec![vec![K::Plus], vec![K::Plus]]);
    // The "+N" overflow stays on the first page only.
    let with_more: Vec<K> = between(&papers, 900.0, &[K::Plus, K::More(3), K::Own(0)])[0].iter().map(|(k, _)| *k).collect();
    assert_eq!(with_more, vec![K::Plus, K::Own(0)]);
}

#[test]
fn the_row_reaches_no_further_left_than_the_middle_of_the_page() {
    // Owner: many own markers covered the note's title and date; they stop at the page's middle.
    for &(l, r) in &[(0.0f32, 900.0f32), (285.0, 1320.0), (100.0, 400.0), (-300.0, 700.0)] {
        for area_left in [-1000.0f32, 0.0, 300.0] {
            let right = r - GAP;
            let mid = ((l + r) / 2.0).max(area_left);
            for own in 0..40 {
                let width = room([l, r], area_left, right);
                let (kinds, _) = row(own, true, true, width);
                let x0 = right - kinds.len() as f32 * SLOT + GAP;
                // Plus, "+N", pen and eye always show; only a very narrow page has less room.
                if width >= 4.0 * SLOT - GAP {
                    assert!(x0 >= mid - 0.01, "own {own} page {l}..{r}: left {x0} < middle {mid}");
                }
            }
        }
    }
}

#[test]
fn a_tap_that_slides_a_little_still_counts_on_a_marker() {
    // Owner: "the arrow should be able to react to a click or tab in hand mode": a touchpad tap
    // or a click whose finger slides a few px is still a tap on the arrow and the markers.
    use onecoat_viewer::markers::{tapped, TAP_SLIDE};
    assert!(tapped(true, false, true, 0.0), "a plain click");
    assert!(tapped(false, true, true, 3.0), "let go on it after sliding 3 px");
    assert!(tapped(false, true, true, TAP_SLIDE), "up to the slide limit");
    assert!(!tapped(false, true, true, TAP_SLIDE + 1.0), "a real drag scrolls the page instead");
    assert!(!tapped(false, true, false, 2.0), "let go outside it");
    assert!(!tapped(false, false, true, 0.0), "still held");
}

#[test]
fn a_marker_snaps_back_at_least_four_times_faster_than_it_bends() {
    // Owner: "the ease in and ease out need to be different durations! As the snap back of a page
    // marker should be much faster i assume that ease out should be at least 4times shorter time
    // then easein duration".
    use onecoat_viewer::markers::{bend_step, BEND_IN_S, BEND_OUT_S};
    const { assert!(BEND_OUT_S * 4.0 <= BEND_IN_S + 1e-6) };
    let dt = 1.0 / 240.0;
    let (mut p, mut frames_in) = (0.0f32, 0);
    while p < 1.0 {
        p = bend_step(p, true, dt);
        frames_in += 1;
    }
    let mut frames_out = 0;
    while p > 0.0 {
        p = bend_step(p, false, dt);
        frames_out += 1;
    }
    assert!(frames_out * 4 <= frames_in, "in {frames_in} frames, out {frames_out}");
    assert!((frames_in as f32 * dt - BEND_IN_S).abs() < 2.0 * dt);
    // Halfway back on leaving, it snaps from where it is, not from the full bend.
    assert_eq!(bend_step(0.5, false, BEND_OUT_S / 2.0), 0.0);
    // Never past the ends, and a long frame finishes the move.
    assert_eq!(bend_step(0.9, true, 1.0), 1.0);
    assert_eq!(bend_step(0.0, false, dt), 0.0);
}
