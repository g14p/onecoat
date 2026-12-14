use onecoat_viewer::pagefit::{fit, step, Layout};
use onecoat_viewer::view::View;

/// Three A4-ish pages of 400×560 points at zoom 1, stacked like the app does.
fn three() -> Layout {
    Layout { pages: vec![[40.0, 96.0, 440.0, 656.0], [40.0, 684.0, 440.0, 1244.0], [40.0, 1272.0, 440.0, 1832.0]], content: [480.0, 1872.0], center_x: true }
}

const VP: [f32; 2] = [1000.0, 700.0];

#[test]
fn fit_shows_the_whole_page_centred() {
    let l = three();
    let (z, o) = fit(&l, 1, VP);
    // Height limits: (700 - 2·pad) / 560.
    let r = [40.0 * z - o[0], 684.0 * z - o[1], 440.0 * z - o[0], 1244.0 * z - o[1]];
    assert!(r[1] >= 0.0 && r[3] <= VP[1], "{r:?}");
    assert!(((r[1] + r[3]) / 2.0 - VP[1] / 2.0).abs() < 0.5, "centred vertically {r:?}");
    assert!(((r[0] + r[2]) / 2.0 - VP[0] / 2.0).abs() < 0.5, "centred horizontally {r:?}");
    assert!(r[3] - r[1] > VP[1] * 0.9, "fills most of the height");
}

#[test]
fn a_wide_window_is_limited_by_the_width() {
    let l = three();
    let (z, o) = fit(&l, 0, [300.0, 2000.0]);
    let w = 400.0 * z;
    assert!(w <= 300.0 && w > 270.0, "{w}");
    assert!(((40.0 * z - o[0]) + w / 2.0 - 150.0).abs() < 0.5);
}

#[test]
fn first_press_fits_the_page_in_view_second_moves_on() {
    let l = three();
    // At zoom 1, scrolled so page 1 is mostly in view.
    let (z, o) = step(&l, (1.0, [0.0, 700.0]), VP, 1).unwrap();
    assert_eq!((z, o), fit(&l, 1, VP), "the page in view is fitted first");
    let (z2, o2) = step(&l, (z, o), VP, 1).unwrap();
    assert_eq!((z2, o2), fit(&l, 2, VP), "then the next page");
    let (z3, o3) = step(&l, (z2, o2), VP, -1).unwrap();
    assert_eq!((z3, o3), fit(&l, 1, VP), "k goes back a page");
}

#[test]
fn first_press_zooms_out_when_zoomed_in() {
    let l = three();
    let (z, _) = step(&l, (3.0, [200.0, 2000.0]), VP, 1).unwrap();
    assert!(z < 3.0);
}

#[test]
fn at_the_ends_it_stays() {
    let l = three();
    let last = fit(&l, 2, VP);
    assert_eq!(step(&l, last, VP, 1), Some(last));
    let first = fit(&l, 0, VP);
    assert_eq!(step(&l, first, VP, -1), Some(first));
}

#[test]
fn no_pages_no_move() {
    let l = Layout { pages: vec![], content: [0.0, 0.0], center_x: true };
    assert_eq!(step(&l, (1.0, [0.0; 2]), VP, 1), None);
}

#[test]
fn a_tiny_window_stays_within_the_zoom_limits() {
    let l = three();
    let (z, _) = fit(&l, 0, [10.0, 10.0]);
    assert!(z >= onecoat_viewer::view::MIN_ZOOM);
    let (z, _) = fit(&Layout { pages: vec![[40.0, 96.0, 41.0, 97.0]], content: [81.0, 137.0], center_x: true }, 0, VP);
    assert!(z <= onecoat_viewer::view::MAX_ZOOM);
}

#[test]
fn the_view_flies_to_a_fit() {
    let l = three();
    let mut v = View::new();
    let content = |z: f32| [l.content[0] * z, l.content[1] * z];
    let mut t = 0.0;
    v.step(t, content(1.0), VP);
    let (z, o) = fit(&l, 1, VP);
    v.fly_to(z, o);
    assert!((v.rest().0 - z).abs() < 1e-3 && (v.rest().1[1] - o[1]).abs() < 0.5, "rest {:?} vs {:?}", v.rest(), (z, o));
    for _ in 0..200 {
        t += 1.0 / 60.0;
        let zz = v.zoom;
        v.step(t, content(zz), VP);
    }
    assert!((v.zoom - z).abs() < 1e-3, "zoom {} vs {z}", v.zoom);
    assert!((v.offset[0] - o[0]).abs() < 1.0 && (v.offset[1] - o[1]).abs() < 1.0, "offset {:?} vs {o:?}", v.offset);
    // A second fly while the first is under way: rest() already knows the destination.
    let (z2, o2) = fit(&l, 2, VP);
    v.fly_to(z2, o2);
    for _ in 0..200 {
        t += 1.0 / 60.0;
        let zz = v.zoom;
        v.step(t, content(zz), VP);
    }
    assert!((v.offset[1] - o2[1]).abs() < 1.0, "{:?} vs {o2:?}", v.offset);
}

#[test]
fn flying_at_the_same_zoom_just_scrolls() {
    let l = three();
    let mut v = View::new();
    let (z, o) = fit(&l, 0, VP);
    let mut t = 0.0;
    v.step(t, [l.content[0], l.content[1]], VP);
    v.fly_to(1.0, [o[0] / z, 900.0]);
    for _ in 0..200 {
        t += 1.0 / 60.0;
        v.step(t, [l.content[0], l.content[1]], VP);
    }
    assert!((v.offset[1] - 900.0).abs() < 1.0, "{:?}", v.offset);
    assert_eq!(v.zoom, 1.0);
}

#[test]
fn first_and_last_fit_the_ends() {
    use onecoat_viewer::pagefit::{edge, fit, Layout};
    let l = Layout { pages: vec![[0.0, 0.0, 100.0, 140.0], [0.0, 150.0, 100.0, 290.0], [0.0, 300.0, 100.0, 440.0]], content: [100.0, 440.0], center_x: true };
    let vp = [400.0, 300.0];
    assert_eq!(edge(&l, vp, false), Some(fit(&l, 0, vp)));
    assert_eq!(edge(&l, vp, true), Some(fit(&l, 2, vp)));
    let empty = Layout { pages: vec![], content: [0.0, 0.0], center_x: true };
    assert_eq!(edge(&empty, vp, true), None);
}

fn ten_pages() -> Layout {
    let pages = (0..10).map(|i| [0.0, i as f32 * 150.0, 100.0, i as f32 * 150.0 + 140.0]).collect();
    Layout { pages, content: [100.0, 1500.0], center_x: true }
}

#[test]
fn a_count_moves_that_many_pages() {
    use onecoat_viewer::pagefit::step_by;
    let l = ten_pages();
    let vp = [400.0, 300.0];
    let at2 = fit(&l, 2, vp);
    assert_eq!(step_by(&l, at2, vp, 4), Some(fit(&l, 6, vp)), "4j from page 3 shows page 7");
    assert_eq!(step_by(&l, fit(&l, 6, vp), vp, -22), Some(fit(&l, 0, vp)), "22k stops at the first page");
    assert_eq!(step_by(&l, at2, vp, 40), Some(fit(&l, 9, vp)), "and 40j at the last");
    assert_eq!(step_by(&l, at2, vp, 1), step(&l, at2, vp, 1), "1j is j");
}

#[test]
fn a_count_with_g_goes_to_that_page() {
    use onecoat_viewer::pagefit::numbered;
    let l = ten_pages();
    let vp = [400.0, 300.0];
    assert_eq!(numbered(&l, vp, 5), Some(fit(&l, 4, vp)), "5G: page 5");
    assert_eq!(numbered(&l, vp, 99), Some(fit(&l, 9, vp)));
    assert_eq!(numbered(&l, vp, 0), Some(fit(&l, 0, vp)));
}

/// A new upright A4 note opens zoomed so its page fills the window's width, from the top
/// (INTENTIONS 120).
#[test]
fn width_fills_the_window_from_the_top() {
    // An A4 upright page, 595 × 842 at zoom 1, under a 96 pt header.
    let l = Layout { pages: vec![[40.0, 96.0, 635.0, 938.0]], content: [675.0, 978.0], center_x: true };
    let (z, o) = onecoat_viewer::pagefit::fill_width(&l, 0, [1300.0, 900.0]);
    let pad = onecoat_viewer::pagefit::PAD;
    assert!((595.0 * z - (1300.0 - 2.0 * pad)).abs() < 0.5, "page width on screen {}", 595.0 * z);
    assert!(z > 1.5, "zoomed in: {z}");
    // The page's left edge sits PAD in from the window's left, and the title above is in view.
    assert!((40.0 * z - o[0] - pad).abs() < 0.5, "left edge at {}", 40.0 * z - o[0]);
    assert_eq!(o[1], 0.0);
}

/// In a narrow window the page is never shown smaller than fitted to it.
#[test]
fn width_fill_in_a_narrow_window() {
    let l = Layout { pages: vec![[40.0, 96.0, 635.0, 938.0]], content: [675.0, 978.0], center_x: true };
    let (z, _) = onecoat_viewer::pagefit::fill_width(&l, 0, [400.0, 900.0]);
    assert!((595.0 * z - (400.0 - 2.0 * onecoat_viewer::pagefit::PAD)).abs() < 0.5);
}

/// Ctrl+Shift+Plus: the page in view fills the width, the spot at the top stays (INTENTIONS 126).
#[test]
fn fit_width_fills_the_width_with_the_page_in_view() {
    let l = three();
    let pad = onecoat_viewer::pagefit::PAD;
    // At zoom 1 scrolled to page 2's top.
    let (z, o) = onecoat_viewer::pagefit::fit_width(&l, (1.0, [0.0, 684.0]), VP);
    assert!((400.0 * z - (VP[0] - 2.0 * pad)).abs() < 0.5, "page width {}", 400.0 * z);
    assert!((40.0 * z - o[0] - pad).abs() < 0.5, "left edge at {}", 40.0 * z - o[0]);
    assert!((o[1] - 684.0 * z).abs() < 0.5, "page 2's top stays at the top: {}", o[1]);
    // Near the end it stops where the content ends.
    let (z, o) = onecoat_viewer::pagefit::fit_width(&l, (1.0, [0.0, 1800.0]), VP);
    assert!((o[1] - (1872.0 * z - VP[1])).abs() < 0.5);
}

#[test]
fn ctrl_shift_plus_is_known_on_german_and_us_keyboards() {
    // Owner: "i think ctrl shift + may not be implemented actually". On a German keyboard Shift
    // turns + into *, which egui has no key for: it reports the key by its place, as "]".
    use eframe::egui::{Key, Modifiers as M};
    use onecoat_viewer::pagefit::fit_width_chord;
    let cs = M::COMMAND | M::SHIFT;
    assert!(fit_width_chord(Key::CloseBracket, Some(Key::CloseBracket), cs), "German: + with Shift");
    assert!(fit_width_chord(Key::Plus, Some(Key::Equals), cs), "US: Shift+= is +");
    assert!(fit_width_chord(Key::Equals, Some(Key::Equals), cs));
    assert!(fit_width_chord(Key::Plus, Some(Key::Plus), cs), "the keypad's +");
    assert!(!fit_width_chord(Key::Plus, Some(Key::Equals), M::COMMAND), "Ctrl+Plus zooms in");
    assert!(!fit_width_chord(Key::CloseBracket, Some(Key::CloseBracket), M::COMMAND), "Ctrl+] alone is not it");
    assert!(!fit_width_chord(Key::CloseCurlyBracket, Some(Key::CloseBracket), cs), "US Ctrl+Shift+] is }}");
    assert!(!fit_width_chord(Key::Plus, Some(Key::Equals), cs | M::ALT));
}

/// gg with the page markers shown (owner's screenshot): the first page whole, and above its top
/// edge room for the markers standing on it ([FREE] points), so they show entirely.
#[test]
fn gg_leaves_room_for_the_page_markers_above_the_first_page() {
    use onecoat_viewer::markers::FREE;
    use onecoat_viewer::pagefit::{first_with_room, PAD};
    let l = three();
    let (z, o) = first_with_room(&l, VP, FREE);
    let top = 96.0 * z - o[1];
    let bottom = 656.0 * z - o[1];
    assert!(top >= FREE + PAD - 0.5, "the markers fit above the page: {top}");
    assert!(bottom <= VP[1] + 0.5, "the page shows whole: {bottom}");
    assert!(bottom - top > VP[1] * 0.8, "and still fills most of the window: {}", bottom - top);
    let (zc, oc) = (z, o);
    assert!(((40.0 * zc - oc[0]) + 200.0 * zc - VP[0] / 2.0).abs() < 0.5, "centred across");
    // Without markers to show, gg is the page fitted as before.
    assert_eq!(first_with_room(&l, VP, 0.0), fit(&l, 0, VP));
}
