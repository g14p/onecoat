//! Pencil strokes (pencil.rs): xnotes has no pencil, so a pen stroke that looks like graphite —
//! greyish (saturation under 30 %, channels of similar weight), 70 % ± 20 % opaque, 1 to 8 px wide —
//! is drawn as pencil: graphite with grain copied from photos of pencil on paper, averaged down
//! (mip-mapped) when zoomed out.

use onecoat_viewer::note::Stroke;
use onecoat_viewer::pencil::{is_pencil, pencil_coverage, pencil_coverage_with, Grain, Look, PERIOD};

fn pen(rgba: [u8; 4], width: f64) -> Stroke {
    Stroke { rgba, base_width: width, samples: vec![[0.0, 0.0, 1.0], [50.0, 0.0, 1.0]], ..Default::default() }
}

#[test]
fn grey_translucent_thin_pen_strokes_are_pencil() {
    assert!(is_pencil(&pen([64, 64, 64, 179], 3.0)), "dark grey, 70 %");
    assert!(is_pencil(&pen([0, 0, 0, 179], 2.0)), "black at 70 % is pencil too");
    assert!(is_pencil(&pen([90, 85, 80, 179], 3.0)), "warm grey, saturation 11 %");
    assert!(is_pencil(&pen([128, 128, 128, 128], 1.0)), "50 % and 1 px: the lower ends count");
    assert!(is_pencil(&pen([128, 128, 128, 230], 8.0)), "90 % and 8 px: the upper ends count");
}

#[test]
fn everything_else_stays_ink() {
    assert!(!is_pencil(&pen([64, 64, 64, 255], 3.0)), "opaque: a pen");
    assert!(!is_pencil(&pen([64, 64, 64, 100], 3.0)), "39 %: too faint");
    assert!(!is_pencil(&pen([64, 64, 64, 240], 3.0)), "94 %: too opaque");
    assert!(!is_pencil(&pen([200, 30, 30, 179], 3.0)), "red");
    assert!(!is_pencil(&pen([60, 45, 30, 179], 3.0)), "brown: saturation 50 %");
    assert!(!is_pencil(&pen([64, 64, 64, 179], 0.5)), "thinner than 1");
    assert!(!is_pencil(&pen([64, 64, 64, 179], 9.0)), "wider than 8");
    let mut h = pen([64, 64, 64, 179], 3.0);
    h.tool = "highlighter".into();
    h.highlighter_alpha = Some(0.35);
    assert!(!is_pencil(&h), "a highlighter is never pencil");
}

#[test]
fn similar_channel_weights_are_needed_even_when_dark() {
    // (40, 25, 25) has an HSL saturation of only 23 %, but one channel outweighs the others by half:
    // a dark red, not pencil.
    assert!(!is_pencil(&pen([40, 25, 25, 179], 3.0)));
    // (30, 28, 26): saturation 13 %, channels within a few levels: graphite.
    assert!(is_pencil(&pen([30, 28, 26, 179], 3.0)));
}

#[test]
fn the_grain_varies_up_close_and_evens_out_far_away() {
    let g = Grain::new();
    let stats = |footprint: f32| {
        let v: Vec<f32> = (0..4000).map(|i| g.sample(i as f32 * 0.731, i as f32 * 0.377 + (i % 13) as f32, footprint)).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32;
        (mean, var.sqrt(), v)
    };
    let (m0, s0, v0) = stats(0.25);
    assert!(v0.iter().all(|x| (0.0..=1.0).contains(x)));
    assert!(s0 > 0.08, "up close the paper's tooth shows: {s0}");
    let (m1, s1, _) = stats(64.0);
    assert!(s1 < 0.02, "zoomed far out it is one even tone (the coarse mip level): {s1}");
    assert!((m0 - m1).abs() < 0.03, "and as dark on average: {m0} vs {m1}");
    assert!((0.5..0.85).contains(&m0), "pencil keeps most of its colour: {m0}");
}

#[test]
fn the_grain_tiles_seamlessly_and_is_the_same_every_time() {
    let (a, b) = (Grain::new(), Grain::new());
    for i in 0..200 {
        let (x, y) = (i as f32 * 1.37, i as f32 * 0.91);
        assert_eq!(a.sample(x, y, 0.5), b.sample(x, y, 0.5));
        assert!((a.sample(x, y, 0.5) - a.sample(x + PERIOD, y - PERIOD, 0.5)).abs() < 1e-4);
    }
}

// Graphite as drawn (the owner's reference photo of pencil scribbles): a dense core with soft,
// ragged edges, the paper's grain in streaks that follow the stroke, ends that fade.

fn line(from: [f64; 2], to: [f64; 2], width: f64) -> onecoat_viewer::ink::Coverage {
    pressed(from, to, width, 0.5, 0.25)
}

/// A straight pencil line pressed [p] hard, built at [px] content px a pixel.
fn pressed(from: [f64; 2], to: [f64; 2], width: f64, p: f64, px: f32) -> onecoat_viewer::ink::Coverage {
    looked(from, to, width, p, px, &Look::default())
}

/// A straight pencil line, as [pressed], drawn with [look].
fn looked(from: [f64; 2], to: [f64; 2], width: f64, p: f64, px: f32, look: &Look) -> onecoat_viewer::ink::Coverage {
    let n = 200;
    let samples = (0..=n).map(|i| {
        let t = i as f64 / n as f64;
        [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t, p]
    });
    let s = Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: width, pressure_enabled: false, samples: samples.collect(), ..Default::default() };
    pencil_coverage_with(&onecoat_viewer::ink::ribbon(&s), px, look).unwrap()
}

fn at(c: &onecoat_viewer::ink::Coverage, x: f32, y: f32) -> f32 {
    let i = ((x - c.x0) / c.px) as usize;
    let j = ((y - c.y0) / c.px) as usize;
    c.alpha.get(j * c.width + i).copied().unwrap_or(0) as f32 / 255.0
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len() as f32
}

/// How alike the coverage is one content px apart along [step], over the points [pts].
fn likeness(c: &onecoat_viewer::ink::Coverage, pts: &[[f32; 2]], step: [f32; 2]) -> f32 {
    let a: Vec<f32> = pts.iter().map(|p| at(c, p[0], p[1])).collect();
    let b: Vec<f32> = pts.iter().map(|p| at(c, p[0] + step[0], p[1] + step[1])).collect();
    let (ma, mb) = (mean(&a), mean(&b));
    let cov: f32 = a.iter().zip(&b).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let va: f32 = a.iter().map(|x| (x - ma).powi(2)).sum();
    let vb: f32 = b.iter().map(|y| (y - mb).powi(2)).sum();
    cov / (va * vb).sqrt().max(1e-6)
}

#[test]
fn graphite_is_dense_in_the_middle_and_thin_at_the_edges() {
    // Upright (no tilt), both edges alike.
    let c = looked([0.0, 100.0], [400.0, 100.0], 8.0, 0.5, 0.25, &Look { lean: 0.0, ..Look::default() });
    let row = |dy: f32| mean(&(600..1000).map(|i| at(&c, i as f32 * 0.25, 100.0 + dy)).collect::<Vec<_>>());
    let (mid, edge) = (row(0.0), (row(3.4) + row(-3.4)) / 2.0);
    assert!(mid > 0.5, "a dense core (at a mouse's pressure, the look the owner approved): {mid}");
    assert!(edge > 0.02 && edge < mid * 0.6, "soft edges: {edge} against {mid}");
    assert!(row(6.0) < 0.05, "nothing far outside: {}", row(6.0));
    let core: Vec<f32> = (600..1000).map(|i| at(&c, i as f32 * 0.25, 100.0)).collect();
    let spread = core.iter().map(|v| (v - mid).powi(2)).sum::<f32>() / core.len() as f32;
    assert!(spread.sqrt() > 0.08, "the paper shows through, even in the core: {}", spread.sqrt());
}

#[test]
fn the_grain_streaks_along_the_stroke_whichever_way_it_runs() {
    for (from, to, along) in [([0.0, 100.0], [400.0, 100.0], [1.0, 0.0]), ([100.0, 0.0], [100.0, 400.0], [0.0, 1.0]), ([0.0, 0.0], [300.0, 300.0], [std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2])] {
        let c = line(from, to, 8.0);
        let (fx, fy) = (from[0] as f32, from[1] as f32);
        let (dx, dy) = (to[0] as f32 - fx, to[1] as f32 - fy);
        let len = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = (dx / len, dy / len);
        // Points over the middle of the stroke, inside its core.
        let pts: Vec<[f32; 2]> = (0..2000).map(|k| {
            let s = len * 0.3 + (k / 10) as f32 * len * 0.4 / 200.0;
            let o = ((k % 10) as f32 - 4.5) * 0.25;
            [fx + ux * s - uy * o, fy + uy * s + ux * o]
        }).collect();
        let a = likeness(&c, &pts, [along[0], along[1]]);
        let across = likeness(&c, &pts, [-along[1], along[0]]);
        // The finer, crisper grain (Dec 5) streaks less than before, but still along the stroke.
        assert!(a > across + 0.05, "streaks along {along:?}: {a} along, {across} across");
    }
}

#[test]
fn a_pencil_stroke_fades_where_it_ends() {
    let c = line([0.0, 100.0], [400.0, 100.0], 8.0);
    let stretch = |x0: f32, x1: f32| mean(&((x0 * 4.0) as usize..(x1 * 4.0) as usize).flat_map(|i| [-1.0, 0.0, 1.0].map(|dy| at(&c, i as f32 * 0.25, 100.0 + dy))).collect::<Vec<_>>());
    let (start, middle, end) = (stretch(0.0, 6.0), stretch(150.0, 250.0), stretch(394.0, 400.0));
    assert!(end < middle * 0.75, "lifted at the end: {end} against {middle}");
    assert!(start < middle, "set down at the start: {start} against {middle}");
}

#[test]
fn the_same_stroke_draws_the_same_every_time() {
    let a = line([10.0, 10.0], [200.0, 60.0], 5.0);
    let b = line([10.0, 10.0], [200.0, 60.0], 5.0);
    assert_eq!(a.alpha, b.alpha);
}

#[test]
fn pressing_harder_draws_darker_and_a_little_wider() {
    let body = |c: &onecoat_viewer::ink::Coverage, dy: f32| mean(&(400..1200).map(|i| at(c, i as f32 * 0.25, 100.0 + dy)).collect::<Vec<_>>());
    let (light, mouse, hard) = (pressed([0.0, 100.0], [400.0, 100.0], 8.0, 0.2, 0.25), line([0.0, 100.0], [400.0, 100.0], 8.0), pressed([0.0, 100.0], [400.0, 100.0], 8.0, 1.0, 0.25));
    let (l, m, h) = (body(&light, 0.0), body(&mouse, 0.0), body(&hard, 0.0));
    assert!(l < m && m < h, "darker the harder: {l} < {m} < {h}");
    assert!(h > 0.75, "full pressure is nearly solid graphite: {h}");
    assert!(body(&hard, 4.0) > body(&light, 4.0) * 1.5, "and reaches further out: {} against {}", body(&hard, 4.0), body(&light, 4.0));
}

#[test]
fn a_large_stroke_shared_out_between_threads_draws_the_same_every_time() {
    // A long diagonal at 0.1 content px a pixel: millions of pixels, built in bands by several
    // threads, which must not change a single pixel.
    let a = pressed([0.0, 0.0], [300.0, 220.0], 6.0, 0.7, 0.1);
    assert!(a.width * a.height > 1_000_000);
    for _ in 0..3 {
        assert_eq!(pressed([0.0, 0.0], [300.0, 220.0], 6.0, 0.7, 0.1).alpha, a.alpha);
    }
}

#[test]
fn zoomed_out_the_grain_evens_into_a_tone() {
    // The same line far out (4 content px a pixel): an even grey, not noise.
    let c = pressed([0.0, 100.0], [400.0, 100.0], 8.0, 0.5, 4.0);
    let core: Vec<f32> = (20..80).map(|i| at(&c, i as f32 * 4.0, 100.0)).collect();
    let m = mean(&core);
    let spread = (core.iter().map(|v| (v - m).powi(2)).sum::<f32>() / core.len() as f32).sqrt();
    assert!(m > 0.3, "still graphite: {m}");
    assert!(spread < 0.08, "even: {spread}");
}

/// A pencil stroke through [pts] (content px), pressure 0.5, built at 0.25 content px a pixel.
fn path(pts: &[[f64; 2]], width: f64) -> onecoat_viewer::ink::Coverage {
    path_with(pts, width, &Look::default())
}

fn path_with(pts: &[[f64; 2]], width: f64, look: &Look) -> onecoat_viewer::ink::Coverage {
    let mut samples = Vec::new();
    for w in pts.windows(2) {
        for i in 0..100 {
            let t = i as f64 / 100.0;
            samples.push([w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t, 0.5]);
        }
    }
    let last = pts[pts.len() - 1];
    samples.push([last[0], last[1], 0.5]);
    let s = Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: width, pressure_enabled: false, samples, ..Default::default() };
    pencil_coverage_with(&onecoat_viewer::ink::ribbon(&s), 0.25, look).unwrap()
}

#[test]
fn a_stroke_crossing_itself_is_darker_where_it_crosses() {
    // Right along y = 100, round, then down through x = 150: it crosses itself at (150, 100).
    let c = path(&[[0.0, 100.0], [300.0, 100.0], [300.0, 200.0], [150.0, 200.0], [150.0, 0.0]], 6.0);
    let patch = |x: f32, y: f32| mean(&(0..64).map(|k| at(&c, x - 1.0 + (k % 8) as f32 * 0.25, y - 1.0 + (k / 8) as f32 * 0.25)).collect::<Vec<_>>());
    let crossing = patch(150.0, 100.0);
    let one = (patch(80.0, 100.0) + patch(220.0, 100.0) + patch(150.0, 50.0) + patch(150.0, 150.0)) / 4.0;
    assert!(crossing > one * 1.25, "two layers of graphite where it crosses: {crossing} against {one}");
}

#[test]
fn a_turn_is_not_doubled() {
    // Where a stroke turns round (a U, its legs apart), the turn is one pass of the lead, not two.
    let c = path(&[[0.0, 100.0], [200.0, 100.0], [210.0, 110.0], [200.0, 120.0], [0.0, 120.0]], 6.0);
    let patch = |x: f32, y: f32| mean(&(0..64).map(|k| at(&c, x - 1.0 + (k % 8) as f32 * 0.25, y - 1.0 + (k / 8) as f32 * 0.25)).collect::<Vec<_>>());
    let (turn, leg) = (patch(209.0, 110.0), (patch(100.0, 100.0) + patch(100.0, 120.0)) / 2.0);
    assert!(turn < leg * 1.2, "the turn is not a crossing: {turn} against {leg}");
}

#[test]
fn a_stroke_still_being_drawn_has_no_lifted_end_yet() {
    // While the lead is still down its end is as dark as the rest; the fade comes when it lifts.
    let n = 200;
    let samples: Vec<[f64; 3]> = (0..=n).map(|i| [i as f64 * 2.0, 100.0, 0.5]).collect();
    let s = Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: 8.0, pressure_enabled: false, samples, ..Default::default() };
    let r = onecoat_viewer::ink::ribbon(&s);
    let wet = onecoat_viewer::pencil::pencil_coverage_wet(&r, 0.25, 0).unwrap();
    let done = pencil_coverage(&r, 0.25).unwrap();
    let end = |c: &onecoat_viewer::ink::Coverage| mean(&(1560..1590).flat_map(|i| [-1.0, 0.0, 1.0].map(|dy| at(c, i as f32 * 0.25, 100.0 + dy))).collect::<Vec<_>>());
    let middle = |c: &onecoat_viewer::ink::Coverage| mean(&(600..1000).flat_map(|i| [-1.0, 0.0, 1.0].map(|dy| at(c, i as f32 * 0.25, 100.0 + dy))).collect::<Vec<_>>());
    assert!(end(&wet) > middle(&wet) * 0.8, "wet: the end is not faded: {} against {}", end(&wet), middle(&wet));
    assert!(end(&done) < end(&wet) * 0.8, "lifted, it fades: {} against {}", end(&done), end(&wet));
    // Elsewhere the wet stroke is what the finished one will be.
    assert!((middle(&wet) - middle(&done)).abs() < 0.01);
}

#[test]
fn a_huge_stroke_still_being_drawn_is_built_coarser_to_stay_quick() {
    // A scribble across a whole page at 0.25 content px a pixel would be 30 megapixels.
    let samples: Vec<[f64; 3]> = (0..=400).map(|i| [i as f64 * 4.0, (i % 2) as f64 * 1200.0, 0.5]).collect();
    let s = Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: 6.0, pressure_enabled: false, samples, ..Default::default() };
    let r = onecoat_viewer::ink::ribbon(&s);
    let c = onecoat_viewer::pencil::pencil_coverage_wet(&r, 0.25, 4_000_000).unwrap();
    assert!(c.width * c.height <= 4_100_000, "{} pixels", c.width * c.height);
    assert!(c.px > 0.25);
}

#[test]
fn a_tilted_lead_frays_the_edge_towards_the_hand_only() {
    // The hand up-left (a left-hander's hold): a line to the right frays above, is crisp below.
    for physical in [false, true] {
        let look = Look { physical, ..Look::default() };
        let c = looked([0.0, 100.0], [400.0, 100.0], 8.0, 0.5, 0.25, &look);
        let row = |dy: f32| mean(&(600..1000).map(|i| at(&c, i as f32 * 0.25, 100.0 + dy)).collect::<Vec<_>>());
        let (north, south) = (row(-3.9), row(3.9));
        assert!(north > south + 0.08, "frayed above, crisp below ({physical}): {north} against {south}");
        // A line drawn the other way has the same sides: the hand doesn't move.
        let c = looked([400.0, 100.0], [0.0, 100.0], 8.0, 0.5, 0.25, &look);
        let row = |dy: f32| mean(&(600..1000).map(|i| at(&c, i as f32 * 0.25, 100.0 + dy)).collect::<Vec<_>>());
        assert!(row(-3.9) > row(3.9) + 0.08, "the same sides drawn leftwards ({physical})");
    }
}

#[test]
fn light_pressure_draws_a_thinner_line() {
    // How far out from the centre a line has graphite (coverage above 0.1), at a pressure.
    let width = |p: f64| {
        let c = looked([0.0, 100.0], [400.0, 100.0], 8.0, p, 0.25, &Look { lean: 0.0, ..Look::default() });
        let row = |dy: f32| mean(&(600..1000).map(|i| at(&c, i as f32 * 0.25, 100.0 + dy)).collect::<Vec<_>>());
        (0..80).map(|k| k as f32 * 0.1).take_while(|&dy| row(dy) > 0.1).last().unwrap_or(0.0)
    };
    let (light, mouse, hard) = (width(0.15), width(0.5), width(1.0));
    assert!(light < mouse * 0.8 && mouse < hard, "wider the harder it is pressed: {light} {mouse} {hard}");
}

#[test]
fn a_crossing_darkens_30_percent_less_than_before_but_still_shows() {
    // The owner (Dec 5): crossings looked "too overkill dark"; their extra darkness is cut by
    // 30 %, and must stay noticeable. `cross: 1.0` is how it was before.
    let pts = [[0.0, 100.0], [300.0, 100.0], [300.0, 200.0], [150.0, 200.0], [150.0, 0.0]];
    for look in [Look::default(), Look { physical: true, ..Look::default() }, Look { physical: true, blend: 0.5, ..Look::default() }] {
        let darkening = |l: &Look| {
            let c = path_with(&pts, 6.0, l);
            let patch = |x: f32, y: f32| mean(&(0..64).map(|k| at(&c, x - 1.0 + (k % 8) as f32 * 0.25, y - 1.0 + (k / 8) as f32 * 0.25)).collect::<Vec<_>>());
            let one = (patch(80.0, 100.0) + patch(220.0, 100.0) + patch(150.0, 50.0) + patch(150.0, 150.0)) / 4.0;
            (patch(150.0, 100.0), one)
        };
        let (old, one_old) = darkening(&Look { cross: 1.0, ..look });
        let (new, one) = darkening(&look);
        assert!((one - one_old).abs() < 1e-3, "a single pass is unchanged: {one} against {one_old}");
        let ratio = (new - one) / (old - one);
        assert!((0.62..0.78).contains(&ratio), "physical {} blend {}: darkening {} → {} ({ratio})", look.physical, look.blend, old - one, new - one);
        assert!(new > one + 0.05, "still noticeable: {new} against {one}");
    }
}
