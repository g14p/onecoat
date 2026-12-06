//! Stroke shapes are built on background threads, nearest first (several at once, so they finish
//! roughly in the order asked), and outdated work is dropped.

use onecoat_viewer::ink::{ribbon, Ribbon};
use onecoat_viewer::pencil::FINEST;
use onecoat_viewer::inkwork::{Built, InkWorker, Job};
use onecoat_viewer::note::Stroke;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn strokes(n: usize) -> Arc<Vec<Arc<Vec<Option<Ribbon>>>>> {
    let page: Vec<Option<Ribbon>> = (0..n)
        .map(|k| Some(ribbon(&Stroke { samples: (0..200).map(|i| [i as f64, k as f64 * 5.0, 0.6]).collect(), ..Stroke::default() })))
        .collect();
    Arc::new(vec![Arc::new(page), Arc::new(vec![None])])
}

fn collect(w: &InkWorker, want: usize, gen: u64) -> Vec<(usize, usize, f32, bool)> {
    let end = Instant::now() + Duration::from_secs(20);
    let mut got = Vec::new();
    while got.len() < want && Instant::now() < end {
        for d in w.finished() {
            if d.gen == gen {
                got.push((d.page, d.item, d.px, matches!(d.built, Built::Coverage(_))));
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    got
}

fn job20() -> (Job, Vec<(usize, usize)>) {
    let order: Vec<(usize, usize)> = (0..20).rev().map(|i| (0, i)).collect();
    let translucent = Arc::new(vec![Arc::new((0..20).map(|i| i % 5 == 0).collect::<Vec<bool>>()), Arc::new(vec![false])]);
    (Job { gen: 1, px: 0.5, ribbons: strokes(20), translucent, pencil: Default::default(), order: order.clone(), gpu: false }, order)
}

/// The strokes are taken in the order asked: with one thread they finish in exactly that order.
/// (With several threads they are taken in order too, but finish as each is done, so the order
/// they come back in depends on the machine.)
#[test]
fn builds_the_strokes_in_the_order_asked() {
    let w = InkWorker::with_threads(1, || {});
    let (job, order) = job20();
    w.submit(job);
    let got = collect(&w, 20, 1);
    let items: Vec<_> = got.iter().map(|g| (g.0, g.1)).collect();
    assert_eq!(items, order, "nearest first");
}

/// However many threads build them, every stroke comes back once, at the zoom asked.
#[test]
fn builds_every_stroke_once_with_many_threads() {
    for threads in [2, 7, 32] {
        let w = InkWorker::with_threads(threads, || {});
        let (job, order) = job20();
        w.submit(job);
        let got = collect(&w, 20, 1);
        let mut items: Vec<_> = got.iter().map(|g| (g.0, g.1)).collect();
        items.sort();
        let mut want = order.clone();
        want.sort();
        assert_eq!(items, want, "every stroke, once ({threads} threads)");
        assert!(got.iter().all(|g| g.2 == 0.5));
        assert_eq!(got.iter().filter(|g| g.3).count(), 4, "translucent strokes get a coverage image, the rest a mesh");
    }
}

#[test]
fn a_new_job_replaces_the_old_one() {
    let w = InkWorker::start(|| {});
    let many = strokes(400);
    let tr = Arc::new(vec![Arc::new(vec![false; 400]), Arc::new(vec![false])]);
    w.submit(Job { gen: 1, px: 1.0, ribbons: many.clone(), translucent: tr.clone(), pencil: Default::default(), order: (0..400).map(|i| (0, i)).collect(), gpu: false });
    w.submit(Job { gen: 2, px: 2.0, ribbons: many, translucent: tr, pencil: Default::default(), order: vec![(0, 7), (0, 3)], gpu: false });
    let got = collect(&w, 2, 2);
    let mut items: Vec<usize> = got.iter().map(|g| g.1).collect();
    items.sort();
    assert_eq!(items, vec![3, 7]);
    std::thread::sleep(Duration::from_millis(300));
    let stale = w.finished().into_iter().filter(|d| d.gen == 1).count();
    assert!(stale < 400, "the old job stopped early ({stale} of 400 built)");
}

#[test]
fn pencil_is_never_built_finer_than_its_finest_grain() {
    let w = InkWorker::start(|| {});
    let grey = |k: usize| Some(ribbon(&Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: 4.0, samples: (0..60).map(|i| [i as f64, k as f64 * 9.0, 0.5]).collect(), ..Stroke::default() }));
    let ribbons = Arc::new(vec![Arc::new(vec![grey(0), grey(1)])]);
    let flags = |v: bool| Arc::new(vec![Arc::new(vec![v, v])]);
    // Zoomed far in (0.05 content px a pixel): the pencil is built at FINEST and magnified.
    w.submit(Job { gen: 1, px: 0.05, ribbons, translucent: flags(true), pencil: flags(true), order: vec![(0, 0), (0, 1)], gpu: false });
    let end = Instant::now() + Duration::from_secs(20);
    let mut seen = 0;
    while seen < 2 && Instant::now() < end {
        for d in w.finished() {
            assert_eq!(d.px, 0.05, "told apart by the zoom step it was asked for");
            let Built::Coverage(c) = d.built else { panic!("pencil is a coverage image") };
            assert_eq!(c.px, FINEST, "built at the finest grain, not finer");
            seen += 1;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(seen, 2);
}

#[test]
fn the_wet_worker_builds_the_newest_stroke_and_skips_older_ones() {
    use onecoat_viewer::inkwork::{WetJob, WetWorker};
    let w = WetWorker::start(|| {});
    let stroke = |n: usize| ribbon(&Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: 6.0, samples: (0..n).map(|i| [i as f64, 10.0, 0.5]).collect(), ..Stroke::default() });
    for (id, n) in [(1, 20), (2, 40), (3, 80)] {
        w.submit(WetJob { id, points: n, ribbon: stroke(n), px: 0.5, gpu: false });
    }
    let end = Instant::now() + Duration::from_secs(20);
    let mut last = None;
    while Instant::now() < end {
        if let Some(d) = w.finished() {
            let Built::Coverage(c) = d.built else { panic!("a coverage image") };
            last = Some((d.id, d.points, c.width));
            if d.id == 3 {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let (id, points, width) = last.expect("built");
    assert_eq!((id, points), (3, 80), "the newest");
    assert!(width as f32 * 0.5 > 80.0, "the whole stroke: {width} pixels");
}

#[test]
fn with_the_graphics_card_on_pencil_comes_as_a_plan_and_other_ink_as_before() {
    // "Use GPU for strokes": the worker only plans pencil strokes (the window has the card draw
    // them); pen and translucent ink are built as before.
    let w = InkWorker::start(|| {});
    let stroke = |rgba: [u8; 4], y: f64| Some(ribbon(&Stroke { rgba, base_width: 4.0, samples: (0..60).map(|i| [i as f64, y, 0.5]).collect(), ..Stroke::default() }));
    let ribbons = Arc::new(vec![Arc::new(vec![stroke([0x45, 0x45, 0x45, 179], 0.0), stroke([0, 0, 0, 255], 20.0)])]);
    let pencil = Arc::new(vec![Arc::new(vec![true, false])]);
    let translucent = Arc::new(vec![Arc::new(vec![true, false])]);
    w.submit(Job { gen: 1, px: 0.5, ribbons: ribbons.clone(), translucent, pencil, order: vec![(0, 0), (0, 1)], gpu: true });
    let end = Instant::now() + Duration::from_secs(20);
    let mut got = Vec::new();
    while got.len() < 2 && Instant::now() < end {
        got.extend(w.finished());
        std::thread::sleep(Duration::from_millis(5));
    }
    got.sort_by_key(|d| d.item);
    let Built::Plan(plan) = &got[0].built else { panic!("pencil is a plan for the card") };
    assert!(matches!(got[1].built, Built::Mesh(_)), "pen is a mesh");
    // Drawn on the processor, the plan is exactly the stroke's image.
    let r = ribbons[0][0].as_ref().unwrap();
    let want = onecoat_viewer::pencil::pencil_coverage(r, 0.5).unwrap();
    let c = plan.raster();
    assert_eq!((c.x0, c.y0, c.px, c.width, c.height), (want.x0, want.y0, want.px, want.width, want.height));
    assert!(c.alpha == want.alpha && c.relief == want.relief);
}
