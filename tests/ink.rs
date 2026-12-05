//! The ink ribbon: a port of xnotes' StrokeEngine (docs/xnote-format/06-rendering.md).

use onecoat_viewer::ink::{logistic_ease, mesh, ribbon};
use onecoat_viewer::note::Stroke;

fn stroke(samples: Vec<[f64; 3]>) -> Stroke {
    Stroke { samples, ..Stroke::default() }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn logistic_ease_keeps_the_ends() {
    assert!(close(logistic_ease(0.0, 8.0) as f32, 0.0));
    assert!(close(logistic_ease(1.0, 8.0) as f32, 1.0));
    assert!(close(logistic_ease(0.5, 8.0) as f32, 0.5));
    assert!(logistic_ease(0.25, 8.0) < 0.25, "S-curve: light pressure moves width gently");
    assert_eq!(logistic_ease(0.3, 0.0), 0.3);
}

#[test]
fn a_single_sample_is_a_dot_of_the_pressure_width() {
    let r = ribbon(&stroke(vec![[10.0, 20.0, 1.0]]));
    assert_eq!(r.centre, vec![[10.0, 20.0]]);
    // base 3, full pressure: half width 1.5
    assert!(close(r.half[0], 1.5), "{:?}", r.half);
    let light = ribbon(&stroke(vec![[0.0, 0.0, 0.0]]));
    assert!(close(light.half[0], 1.5 * 0.35), "zero pressure is the min factor: {:?}", light.half);
}

#[test]
fn widths_follow_pressure_and_switch_off_for_the_highlighter() {
    let pts: Vec<[f64; 3]> = (0..40).map(|i| [i as f64 * 2.0, 0.0, if i < 20 { 0.1 } else { 0.9 }]).collect();
    let r = ribbon(&stroke(pts.clone()));
    assert!(r.half[35] > r.half[10] * 1.8, "harder press, wider ink: {} vs {}", r.half[35], r.half[10]);

    let hl = Stroke { tool: "highlighter".into(), pressure_enabled: false, pressure_min_factor: 1.0, base_width: 16.0, ..stroke(pts) };
    let r = ribbon(&hl);
    assert!(r.half.iter().all(|h| close(*h, 8.0)), "{:?}", &r.half[..3]);
}

#[test]
fn straight_strokes_keep_their_end_points() {
    let s = Stroke { straight: true, ..stroke(vec![[0.0, 0.0, 1.0], [100.0, 0.0, 1.0]]) };
    let r = ribbon(&s);
    assert_eq!(r.centre, vec![[0.0, 0.0], [100.0, 0.0]]);
    // Smoothing pulls an unstraight two-point stroke's end back toward its start.
    let r = ribbon(&stroke(vec![[0.0, 0.0, 1.0], [100.0, 0.0, 1.0]]));
    assert!(r.centre[1][0] < 100.0);
}

#[test]
fn smoothing_follows_the_path_not_the_sample_count() {
    // The same straight line sampled densely and sparsely ends at nearly the same place.
    let dense: Vec<[f64; 3]> = (0..=100).map(|i| [i as f64, 0.0, 1.0]).collect();
    let sparse: Vec<[f64; 3]> = (0..=10).map(|i| [i as f64 * 10.0, 0.0, 1.0]).collect();
    let a = ribbon(&stroke(dense)).centre.last().copied().unwrap();
    let b = ribbon(&stroke(sparse)).centre.last().copied().unwrap();
    assert!((a[0] - b[0]).abs() < 1.0, "{a:?} vs {b:?}");
}

#[test]
fn the_calligraphy_nib_is_thicker_going_down_than_across() {
    let mut down: Vec<[f64; 3]> = (0..30).map(|i| [0.0, i as f64 * 2.0, 1.0]).collect();
    let across: Vec<[f64; 3]> = (0..30).map(|i| [i as f64 * 2.0, 0.0, 1.0]).collect();
    let nib = |s| Stroke { tool: "calligraphy".into(), direction_strength: 0.6, ..stroke(s) };
    let d = ribbon(&nib(down.clone())).half[15];
    let a = ribbon(&nib(across)).half[15];
    assert!(d > a * 1.4, "down {d} across {a}");
    down.reverse();
    let up = ribbon(&nib(down)).half[15];
    assert!(up < d, "up strokes are thin: {up} vs {d}");
}

#[test]
fn mesh_is_triangles_covering_the_ribbon_and_caps() {
    let r = ribbon(&stroke((0..10).map(|i| [i as f64 * 5.0, 0.0, 1.0]).collect()));
    let tris = mesh(&r);
    assert_eq!(tris.len() % 3, 0);
    // 9 segments × 2 triangles, plus two round caps.
    assert!(tris.len() >= 9 * 2 * 3 + 2 * 3 * 8);
    let (minx, maxx) = tris.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    assert!(minx < 0.0 && maxx > r.centre.last().unwrap()[0], "caps reach past the ends");
    assert!(mesh(&ribbon(&stroke(vec![[0.0, 0.0, 1.0]]))).len() >= 3 * 8, "a dot is a disc");
    assert!(mesh(&ribbon(&stroke(vec![]))).is_empty());
}

#[test]
fn end_caps_do_not_overlap_the_ribbon() {
    // Translucent ink (the highlighter) shows any triangle drawn twice as a darker patch, so the
    // round ends are half discs that lie outside the ribbon.
    let r = ribbon(&stroke(vec![[0.0, 0.0, 1.0], [50.0, 0.0, 1.0], [100.0, 0.0, 1.0]]));
    let tris = mesh(&r);
    let (start, end) = (r.centre[0], r.centre[2]);
    let mut caps = 0;
    for t in tris.chunks(3) {
        let cx = (t[0][0] + t[1][0] + t[2][0]) / 3.0;
        // Cap triangles fan out from an end point; the ribbon's own quads never touch the centreline.
        if t.contains(&start) {
            caps += 1;
            assert!(cx <= start[0] + 1e-3, "start cap reaches into the ribbon: {t:?}");
        }
        if t.contains(&end) {
            caps += 1;
            assert!(cx >= end[0] - 1e-3, "end cap reaches into the ribbon: {t:?}");
        }
    }
    assert!(caps >= 8, "both ends are rounded");
}

// --- anti-aliasing: a soft one-pixel edge, and hairlines drawn faint instead of broken ---

use onecoat_viewer::ink::aa_mesh;

/// The coverage the anti-aliased mesh gives across the stroke at its middle point, sampled along
/// the normal: how much ink a screen pixel there would get.
fn coverage_across(m: &onecoat_viewer::ink::AaMesh, at: [f32; 2], offset: f32) -> f32 {
    let p = [at[0], at[1] + offset];
    let mut best: f32 = 0.0;
    for t in m.idx.chunks(3) {
        let (a, b, c) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
        let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
        if d.abs() < 1e-12 {
            continue;
        }
        let l1 = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / d;
        let l2 = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / d;
        let l3 = 1.0 - l1 - l2;
        if l1 >= -1e-4 && l2 >= -1e-4 && l3 >= -1e-4 {
            best = best.max(l1 * m.cov[t[0] as usize] + l2 * m.cov[t[1] as usize] + l3 * m.cov[t[2] as usize]);
        }
    }
    best
}

fn line(half: f32) -> onecoat_viewer::ink::Ribbon {
    onecoat_viewer::ink::Ribbon { centre: (0..=20).map(|i| [i as f32 * 5.0, 0.0]).collect(), half: vec![half; 21], pressure: vec![] }
}

#[test]
fn aa_mesh_is_well_formed() {
    for half in [0.05f32, 0.3, 0.5, 2.0, 20.0] {
        let m = aa_mesh(&line(half), 1.0);
        assert_eq!(m.idx.len() % 3, 0);
        assert_eq!(m.pos.len(), m.cov.len());
        assert!(m.idx.iter().all(|i| (*i as usize) < m.pos.len()));
        assert!(m.pos.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
        assert!(m.cov.iter().all(|c| (0.0..=1.0).contains(c)));
    }
    assert!(aa_mesh(&onecoat_viewer::ink::Ribbon { centre: vec![], half: vec![], pressure: vec![] }, 1.0).idx.is_empty());
    let dot = aa_mesh(&onecoat_viewer::ink::Ribbon { centre: vec![[3.0, 4.0]], half: vec![2.0], pressure: vec![] }, 1.0);
    assert!(coverage_across(&dot, [3.0, 4.0], 0.0) > 0.99, "a dot is solid in the middle");
    assert!(coverage_across(&dot, [3.0, 4.0], 2.6) < 0.01, "and fades out within a pixel of its edge");
}

#[test]
fn thick_ink_is_solid_with_a_one_pixel_soft_edge() {
    // Half width 4 px at 1 screen px per content px.
    let m = aa_mesh(&line(4.0), 1.0);
    let mid = [50.0, 0.0];
    assert!(coverage_across(&m, mid, 0.0) > 0.99);
    assert!(coverage_across(&m, mid, 3.4) > 0.99, "solid up to half a pixel inside the edge");
    let edge = coverage_across(&m, mid, 4.0);
    assert!((edge - 0.5).abs() < 0.05, "half covered right at the edge: {edge}");
    assert!(coverage_across(&m, mid, 4.6) < 0.01, "nothing half a pixel outside");
}

#[test]
fn hairlines_are_faint_but_unbroken() {
    // 0.1 px wide on screen: a 1 px band at a tenth of the strength, all along the stroke.
    let m = aa_mesh(&line(0.05), 1.0);
    for x in [2.5f32, 12.5, 37.5, 62.5, 97.5] {
        let c = coverage_across(&m, [x, 0.0], 0.0);
        assert!((c - 0.1).abs() < 0.02, "coverage {c} at x={x}: ink must not break up");
    }
    assert!(coverage_across(&m, [50.0, 0.0], 0.5) > 0.04, "the band is a full pixel wide");
}

#[test]
fn the_soft_edge_is_one_screen_pixel_at_any_zoom() {
    // Zoomed out to a quarter: one screen pixel is four content px.
    let m = aa_mesh(&line(8.0), 4.0);
    assert!(coverage_across(&m, [50.0, 0.0], 5.9) > 0.99);
    assert!(coverage_across(&m, [50.0, 0.0], 10.1) < 0.01);
}

// --- translucent ink (highlighters): one stroke is one even layer, even where it crosses itself ---

use onecoat_viewer::ink::coverage;

fn cov_at(c: &onecoat_viewer::ink::Coverage, x: f32, y: f32) -> u8 {
    let (i, j) = (((x - c.x0) / c.px) as usize, ((y - c.y0) / c.px) as usize);
    c.alpha[j * c.width + i]
}

#[test]
fn a_self_crossing_stroke_is_one_even_layer() {
    // A loop: right along y=0, down, back left, then up across its own start (crossing at x=20).
    let mut pts: Vec<[f32; 2]> = (0..=40).map(|i| [i as f32 * 2.0, 0.0]).collect();
    pts.extend((1..=10).map(|i| [80.0, i as f32 * 2.0]));
    pts.extend((1..=30).map(|i| [80.0 - i as f32 * 2.0, 20.0]));
    pts.extend((1..=20).map(|i| [20.0, 20.0 - i as f32 * 2.0]));
    let r = onecoat_viewer::ink::Ribbon { half: vec![4.0; pts.len()], centre: pts, pressure: vec![] };
    let c = coverage(&r, 1.0).unwrap();
    assert_eq!(cov_at(&c, 20.0, 0.0), 255, "the crossing is covered once, fully");
    assert_eq!(cov_at(&c, 50.0, 0.0), 255, "like anywhere else inside");
    assert_eq!(cov_at(&c, 50.0, 10.0), 0, "the inside of the loop stays empty");
    // A soft edge: crossing the ribbon's edge, some pixel is partly covered.
    let thick = onecoat_viewer::ink::Ribbon { half: vec![4.3; r.centre.len()], centre: r.centre.clone(), pressure: vec![] };
    let c2 = coverage(&thick, 1.0).unwrap();
    let column: Vec<u8> = (0..20).map(|k| cov_at(&c2, 50.0, 2.0 + k as f32 * 0.25)).collect();
    assert!(column.iter().any(|v| *v > 20 && *v < 235), "soft edge expected: {column:?}");
}

#[test]
fn a_stroke_going_back_over_itself_has_no_holes() {
    // Out and straight back along the same line: winding cancels if done wrong.
    let mut pts: Vec<[f32; 2]> = (0..=30).map(|i| [i as f32 * 2.0, 0.0]).collect();
    pts.extend((1..=30).map(|i| [60.0 - i as f32 * 2.0, 0.5]));
    let r = onecoat_viewer::ink::Ribbon { half: vec![5.0; pts.len()], centre: pts, pressure: vec![] };
    let c = coverage(&r, 1.0).unwrap();
    for x in [5.0f32, 20.0, 40.0, 58.0] {
        assert_eq!(cov_at(&c, x, 0.0), 255, "hole at x={x}");
    }
}

#[test]
fn coverage_is_sized_to_the_ink() {
    let r = onecoat_viewer::ink::Ribbon { centre: vec![[10.0, 10.0], [110.0, 10.0]], half: vec![3.0, 3.0], pressure: vec![] };
    let c = coverage(&r, 0.5).unwrap(); // two pixels per content px
    assert!(c.x0 <= 7.0 && c.y0 <= 7.0);
    assert!(c.x0 + c.width as f32 * c.px >= 113.0 && c.y0 + c.height as f32 * c.px >= 13.0);
    assert_eq!(c.alpha.len(), c.width * c.height);
    assert!(coverage(&onecoat_viewer::ink::Ribbon { centre: vec![], half: vec![], pressure: vec![] }, 1.0).is_none());
    // A huge stroke at a huge zoom stays within a sane size (pixels get coarser instead).
    let big = onecoat_viewer::ink::Ribbon { centre: vec![[0.0, 0.0], [20000.0, 0.0]], half: vec![10.0, 10.0], pressure: vec![] };
    let c = coverage(&big, 0.1).unwrap();
    assert!(c.width <= 8192 && c.height <= 8192, "{}x{}", c.width, c.height);
}
