use onecoat_viewer::gpupencil::layered;
use onecoat_viewer::ink::Coverage;
use onecoat_viewer::note::Stroke;
use onecoat_viewer::pencil::{pencil_coverage, pencil_rgba};
fn img(pts: [[f64; 2]; 2], p: f64) -> (Coverage, Vec<[u8; 4]>) {
    let samples = (0..=200).map(|i| { let t = i as f64 / 200.0; [pts[0][0] + (pts[1][0] - pts[0][0]) * t, pts[0][1] + (pts[1][1] - pts[0][1]) * t, p] }).collect();
    let s = Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: 6.0, pressure_enabled: true, samples, ..Default::default() };
    let c = pencil_coverage(&onecoat_viewer::ink::ribbon(&s), 0.25).unwrap();
    let rgba = pencil_rgba(&c, [0x45; 3], 1.0);
    (c, rgba)
}
fn at(i: &(Coverage, Vec<[u8; 4]>), x: f32, y: f32) -> [f32; 4] {
    let c = &i.0;
    let (u, v) = (((x - c.x0) / c.px) as i64, ((y - c.y0) / c.px) as i64);
    if u < 0 || v < 0 || u >= c.width as i64 || v >= c.height as i64 { return [0.0; 4]; }
    i.1[v as usize * c.width + u as usize].map(|b| b as f32 / 255.0)
}
#[test]
fn two_overlapping_pencil_strokes_darken_30_percent_less_than_before_but_still_show() {
    // The owner (Dec 5): overlaps looked "too overkill dark"; 30 % less, still noticeable.
    // Plain layering (keep 1) is how it was; measured against a single line, at a mouse's
    // pressure; lighter keeps a little more, harder a little less.
    use onecoat_viewer::gpupencil::BETWEEN;
    for (p, lo, hi) in [(0.2, 0.7, 0.9), (0.5, 0.62, 0.78), (0.9, 0.45, 0.7)] {
        let a = img([[0.0, 100.0], [200.0, 100.0]], p);
        let b = img([[100.0, 0.0], [100.0, 200.0]], p);
        let patch = |f: &dyn Fn(f32, f32) -> f32, x: f32, y: f32| (0..256).map(|k| f(x - 2.0 + (k % 16) as f32 * 0.25, y - 2.0 + (k / 16) as f32 * 0.25)).sum::<f32>() / 256.0;
        let one = (patch(&|x, y| at(&a, x, y)[3], 50.0, 100.0) + patch(&|x, y| at(&b, x, y)[3], 100.0, 50.0)) / 2.0;
        let d = |k: f32| patch(&|x, y| layered(&[at(&a, x, y), at(&b, x, y)], k)[3], 100.0, 100.0) - one;
        let ratio = d(BETWEEN) / d(1.0);
        assert!((lo..hi).contains(&ratio), "pressure {p}: {ratio}");
        assert!(d(BETWEEN) > 0.05, "still noticeable at pressure {p}: {}", d(BETWEEN));
    }
    // Where only one stroke is, nothing changes.
    let one = [0.2, 0.2, 0.2, 0.7];
    assert_eq!(layered(&[one, [0.0; 4]], BETWEEN), one);
}
