//! Overlapping pencil strokes composited on the processor (layering.rs), the same for the
//! graphics card's strokes and the processor's: the owner wants both to look the same.
use onecoat_viewer::gpupencil::{layered, BETWEEN};
use onecoat_viewer::layering::{clusters, composite, Entry, PencilImage};

fn img(x0: f32, y0: f32, w: usize, h: usize, v: [u8; 4]) -> PencilImage {
    PencilImage { x0, y0, px: 0.5, width: w, height: h, rgba: vec![v; w * h] }
}

#[test]
fn overlapping_strokes_in_a_row_are_one_cluster_others_stay_apart() {
    let r = |x: f32, y: f32| [x, y, x + 10.0, y + 10.0];
    // 0 and 1 overlap, 2 is apart, a pen stroke (3) ends the run, 4 overlaps 1 but is in a new run.
    let e = vec![Entry::Pencil(0, r(0.0, 0.0)), Entry::Pencil(1, r(5.0, 5.0)), Entry::Pencil(2, r(50.0, 50.0)), Entry::Other, Entry::Pencil(4, r(6.0, 6.0))];
    assert_eq!(clusters(&e), vec![vec![0, 1]]);
    // Overlap through a third stroke joins all three.
    let e = vec![Entry::Pencil(0, r(0.0, 0.0)), Entry::Pencil(1, r(24.0, 0.0)), Entry::Pencil(2, r(8.0, 0.0)), Entry::Pencil(3, r(16.0, 0.0))];
    assert_eq!(clusters(&e), vec![vec![0, 1, 2, 3]]);
}

#[test]
fn the_composite_is_the_layering_of_its_strokes_pixel_by_pixel() {
    let a = img(0.0, 0.0, 4, 2, [40, 40, 40, 150]);
    let b = img(1.0, 0.5, 4, 2, [60, 60, 60, 200]); // 2 px right, 1 px down
    let c = composite(&[&a, &b], BETWEEN).expect("same grid");
    assert_eq!((c.x0, c.y0, c.width, c.height), (0.0, 0.0, 6, 3));
    let f = |p: [u8; 4]| p.map(|v| v as f32 / 255.0);
    let want = |l: &[[f32; 4]]| layered(l, BETWEEN).map(|v| (v * 255.0).round() as u8);
    assert_eq!(c.rgba[0], [40, 40, 40, 150], "only a");
    assert_eq!(c.rgba[6 + 2], want(&[f(a.rgba[0]), f(b.rgba[0])]), "both");
    assert_eq!(c.rgba[2 * 6 + 5], [60, 60, 60, 200], "only b");
    assert_eq!(c.rgba[2 * 6], [0, 0, 0, 0], "neither");
}

#[test]
fn strokes_on_different_grids_are_not_merged() {
    let a = img(0.0, 0.0, 4, 2, [40, 40, 40, 150]);
    let mut b = img(1.0, 0.5, 4, 2, [60, 60, 60, 200]);
    b.px = 1.0;
    assert!(composite(&[&a, &b], BETWEEN).is_none());
}

#[test]
fn pencil_images_lie_on_whole_pixels() {
    // So the strokes of a cluster share one grid.
    use onecoat_viewer::note::Stroke;
    for (x, y, px) in [(10.3, 7.77, 0.5f32), (-3.1, 2.2, 0.25), (100.01, 50.6, 1.0)] {
        let s = Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: 4.0, samples: (0..20).map(|i| [x + i as f64, y, 0.5]).collect(), ..Default::default() };
        let c = onecoat_viewer::pencil::pencil_coverage(&onecoat_viewer::ink::ribbon(&s), px).unwrap();
        for v in [c.x0, c.y0] {
            assert!(((v / px) - (v / px).round()).abs() < 1e-3, "{v} at {px}");
        }
    }
}
