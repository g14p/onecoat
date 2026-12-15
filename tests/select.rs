//! Lasso selection, by xnotes' rule (SelectionMath): an item is in when the loop touches what the
//! item draws (its ink, a shape's outline, an image's edge, a text box's frame) or goes all the
//! way round it. A loop round writing inside a box that stays clear of the box's outline leaves
//! the box out. Locked items are never selected; grouped items select together.

use onecoat_viewer::doc::Doc;
use onecoat_viewer::select::{erased, hit, lasso};
use serde_json::{json, Value};

fn page(items: Vec<Value>) -> Doc {
    let m = json!({"format": "xnote", "pages": [{"width": 1240, "height": 1754, "items": items}]});
    Doc { manifest: std::sync::Arc::new(m), entries: vec![] }
}

fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

fn stroke(pts: &[[f64; 2]], width: f64) -> Value {
    json!({"kind": "stroke", "tool": "pen", "config": {"base_width": width, "rgba": [0,0,0,255]}, "samples": pts.iter().map(|p| [p[0], p[1], 0.5]).collect::<Vec<_>>()})
}

fn sel(d: &Doc, ring: &[[f64; 2]]) -> Vec<usize> {
    lasso(&d.note().pages[0].items, d.items(0), ring)
}

#[test]
fn a_loop_round_ink_or_crossing_it_selects_it() {
    let d = page(vec![
        stroke(&[[100.0, 100.0], [200.0, 120.0]], 3.0),     // 0: inside the loop
        stroke(&[[250.0, 100.0], [600.0, 100.0]], 3.0),     // 1: crosses the loop's edge
        stroke(&[[800.0, 800.0], [900.0, 900.0]], 3.0),     // 2: far away
        stroke(&[[310.0, 100.0], [400.0, 100.0]], 20.0),    // 3: outside, but its thick ink reaches the edge
    ]);
    assert_eq!(sel(&d, &square(50.0, 50.0, 300.0, 300.0)), vec![0, 1, 3]);
    assert!(sel(&d, &[[0.0, 0.0], [10.0, 10.0]]).is_empty(), "two points are no loop");
}

#[test]
fn writing_inside_a_box_can_be_taken_without_the_box() {
    let d = page(vec![
        json!({"kind": "shape", "shape": "rectangle", "start": [100, 100], "end": [700, 500], "stroke_width": 3}),
        stroke(&[[300.0, 300.0], [400.0, 310.0]], 3.0),
    ]);
    assert_eq!(sel(&d, &square(250.0, 250.0, 450.0, 400.0)), vec![1], "the loop stays clear of the box's outline");
    assert_eq!(sel(&d, &square(50.0, 50.0, 800.0, 600.0)), vec![0, 1], "round the whole box: both");
}

#[test]
fn images_and_text_boxes_by_their_edge() {
    let d = page(vec![
        json!({"kind": "image", "asset": "a.png", "rect": [100, 100, 400, 300]}),
        json!({"kind": "text", "pos": [600, 100], "width": 300, "text": "hello", "point_size": 13}),
    ]);
    assert_eq!(sel(&d, &square(450.0, 50.0, 650.0, 150.0)), vec![0, 1], "the loop crosses both edges");
    assert!(sel(&d, &square(200.0, 200.0, 300.0, 300.0)).is_empty(), "a loop inside a picture, touching no edge, is not round it");
}

#[test]
fn locked_items_stay_put_and_groups_go_together() {
    let d = page(vec![
        json!({"kind": "stroke", "locked": true, "samples": [[100, 100, 1], [150, 100, 1]]}),
        json!({"kind": "stroke", "group": 7, "samples": [[120, 120, 1], [130, 130, 1]]}),
        json!({"kind": "stroke", "group": 7, "samples": [[900, 900, 1], [950, 950, 1]]}),
    ]);
    assert_eq!(sel(&d, &square(50.0, 50.0, 300.0, 300.0)), vec![1, 2]);
}

#[test]
fn a_click_picks_the_topmost_item_under_the_pointer() {
    let d = page(vec![
        json!({"kind": "image", "asset": "a.png", "rect": [100, 100, 400, 300]}),
        stroke(&[[150.0, 150.0], [350.0, 150.0]], 4.0),
    ]);
    let items = &d.note().pages[0].items;
    assert_eq!(hit(items, d.items(0), [250.0, 151.0], 5.0), Some(1), "the ink, drawn on top");
    assert_eq!(hit(items, d.items(0), [250.0, 300.0], 5.0), Some(0), "the picture under it");
    assert_eq!(hit(items, d.items(0), [900.0, 900.0], 5.0), None);
}

#[test]
fn dragging_an_image_corner_resizes_from_the_opposite_corner() {
    use onecoat_viewer::select::resize;
    let r = [100.0, 100.0, 400.0, 200.0];
    // Bottom-right corner (2) dragged out: the top-left stays, the shape is kept.
    let out = resize(r, 2, [700.0, 500.0], true);
    assert_eq!([out[0], out[1]], [100.0, 100.0]);
    assert!((out[2] / out[3] - 2.0).abs() < 1e-9, "aspect kept: {out:?}");
    assert!(out[2] >= 600.0 - 1e-9, "follows the pointer's larger pull: {out:?}");
    // Top-left (0) dragged in, freely: the bottom-right stays.
    let out = resize(r, 0, [200.0, 150.0], false);
    assert_eq!(out, [200.0, 150.0, 300.0, 150.0]);
    // Dragged past the opposite corner: never inside out, never smaller than a few px.
    let out = resize(r, 2, [0.0, 0.0], true);
    assert!(out[2] >= 8.0 && out[3] >= 4.0 && out[0] == 100.0 && out[1] == 100.0, "{out:?}");
}

#[test]
fn an_image_has_eight_handles_and_the_edge_ones_stretch_one_way() {
    use onecoat_viewer::select::{handles, resize};
    let r = [100.0, 100.0, 400.0, 200.0];
    // Corners 0–3 clockwise from the top left, then the middles of the top, right, bottom, left.
    assert_eq!(
        handles(r),
        [[100.0, 100.0], [500.0, 100.0], [500.0, 300.0], [100.0, 300.0], [300.0, 100.0], [500.0, 200.0], [300.0, 300.0], [100.0, 200.0]]
    );
    // The right edge (5) changes the width alone, whatever the pointer's height, aspect or not.
    assert_eq!(resize(r, 5, [700.0, 900.0], true), [100.0, 100.0, 600.0, 200.0]);
    // The bottom edge (6): the height alone.
    assert_eq!(resize(r, 6, [0.0, 250.0], true), [100.0, 100.0, 400.0, 150.0]);
    // The top (4) and left (7) edges move that side; the opposite one stays.
    assert_eq!(resize(r, 4, [300.0, 50.0], false), [100.0, 50.0, 400.0, 250.0]);
    assert_eq!(resize(r, 7, [400.0, 0.0], false), [400.0, 100.0, 100.0, 200.0]);
    // Past the opposite edge: never inside out, never thinner than a few px.
    let out = resize(r, 7, [900.0, 200.0], false);
    assert!(out[2] >= 4.0 && out[0] + out[2] == 500.0 && out[1] == 100.0 && out[3] == 200.0, "{out:?}");
}

#[test]
fn a_pasted_image_gets_a_sensible_size_on_the_page() {
    use onecoat_viewer::select::place_image;
    // Small: its own pixels, centred where it is put.
    assert_eq!(place_image(200, 100, [600.0, 400.0], 1240.0), [500.0, 350.0, 200.0, 100.0]);
    // A big screenshot: scaled down to most of the page width, shape kept.
    let r = place_image(3840, 2160, [620.0, 800.0], 1240.0);
    assert!((r[2] - 1240.0 * 0.8).abs() < 1e-9 && (r[2] / r[3] - 3840.0 / 2160.0).abs() < 1e-9, "{r:?}");
    assert!((r[0] + r[2] / 2.0 - 620.0).abs() < 1e-9);
}

/// The stroke eraser, as on the phone (EraseRule): it takes whole any stroke, shape outline or
/// tape its circle touches, and never pictures, text boxes or locked items. OneCoat sweeps the
/// circle along the pointer's path, so a fast swipe cannot jump over a line.
#[test]
fn the_stroke_eraser_takes_whole_lines_its_circle_touches() {
    let d = page(vec![
        stroke(&[[100.0, 100.0], [300.0, 100.0]], 3.0),                                       // 0: touched mid-line
        stroke(&[[100.0, 200.0], [300.0, 200.0]], 3.0),                                       // 1: out of reach
        json!({"kind": "image", "asset": "a.png", "rect": [150, 50, 100, 100]}),              // 2: pictures stay
        json!({"kind": "text", "pos": [150, 90], "width": 100, "text": "hi", "point_size": 13}), // 3: text stays
        json!({"kind": "shape", "shape": "rectangle", "start": [180, 90], "end": [220, 400], "stroke_width": 3}), // 4: outline touched
        json!({"kind": "stroke", "tool": "pen", "locked": true, "config": {"base_width": 3}, "samples": [[190, 105, 0.5], [210, 105, 0.5]]}), // 5: locked
    ]);
    let items = &d.note().pages[0].items;
    assert_eq!(erased(items, d.items(0), [200.0, 100.0], [200.0, 100.0], 12.0), vec![0, 4]);
    assert!(erased(items, d.items(0), [500.0, 500.0], [500.0, 500.0], 12.0).is_empty());
}

#[test]
fn a_fast_eraser_swipe_takes_what_it_passes_over() {
    let d = page(vec![stroke(&[[200.0, 0.0], [200.0, 400.0]], 3.0)]);
    let items = &d.note().pages[0].items;
    assert_eq!(erased(items, d.items(0), [100.0, 200.0], [300.0, 200.0], 5.0), vec![0], "the swipe crosses the line between two samples of the pointer");
    assert!(erased(items, d.items(0), [100.0, 200.0], [180.0, 200.0], 5.0).is_empty());
}

#[test]
fn the_eraser_does_not_empty_a_filled_shape_it_touches_inside() {
    let d = page(vec![json!({"kind": "shape", "shape": "rectangle", "start": [100, 100], "end": [500, 500], "stroke_width": 3, "fill_rgba": [255, 0, 0, 255]})]);
    let items = &d.note().pages[0].items;
    assert!(erased(items, d.items(0), [300.0, 300.0], [300.0, 300.0], 12.0).is_empty(), "inside, away from the outline");
    assert_eq!(erased(items, d.items(0), [100.0, 300.0], [100.0, 300.0], 12.0), vec![0], "on the outline");
}

#[test]
fn shift_or_ctrl_click_adds_an_item_or_takes_it_out() {
    use onecoat_viewer::select::toggled;
    assert_eq!(toggled(&[2], &[5]), vec![2, 5], "added");
    assert_eq!(toggled(&[2, 5], &[5]), vec![2], "taken out");
    assert_eq!(toggled(&[2, 5], &[2]), vec![5]);
    assert_eq!(toggled(&[5], &[5]), Vec::<usize>::new(), "the last one out: nothing selected");
    // A group goes in and out whole.
    assert_eq!(toggled(&[1], &[3, 4]), vec![1, 3, 4]);
    assert_eq!(toggled(&[1, 3, 4], &[3, 4]), vec![1]);
    assert_eq!(toggled(&[7, 1], &[4]), vec![1, 4, 7], "kept in page order");
}
