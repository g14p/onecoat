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

#[test]
fn builds_every_stroke_in_the_order_asked() {
    let w = InkWorker::start(|| {});
    let ribbons = strokes(20);
    let order: Vec<(usize, usize)> = (0..20).rev().map(|i| (0, i)).collect();
    let translucent = Arc::new(vec![Arc::new((0..20).map(|i| i % 5 == 0).collect::<Vec<bool>>()), Arc::new(vec![false])]);
    w.submit(Job { gen: 1, px: 0.5, ribbons, translucent, pencil: Default::default(), order: order.clone() });
    let got = collect(&w, 20, 1);
    let mut items: Vec<_> = got.iter().map(|g| (g.0, g.1)).collect();
    // Several threads at once: the first half asked is (nearly all) the first half done.
    let early = items[..10].iter().filter(|it| order[..10].contains(it)).count();
    assert!(early >= 8, "nearest first: {items:?}");
    items.sort();
    let mut want = order.clone();
    want.sort();
    assert_eq!(items, want, "every stroke, once");
    assert!(got.iter().all(|g| g.2 == 0.5));
    assert_eq!(got.iter().filter(|g| g.3).count(), 4, "translucent strokes get a coverage image, the rest a mesh");
}

#[test]
fn a_new_job_replaces_the_old_one() {
    let w = InkWorker::start(|| {});
    let many = strokes(400);
    let tr = Arc::new(vec![Arc::new(vec![false; 400]), Arc::new(vec![false])]);
    w.submit(Job { gen: 1, px: 1.0, ribbons: many.clone(), translucent: tr.clone(), pencil: Default::default(), order: (0..400).map(|i| (0, i)).collect() });
    w.submit(Job { gen: 2, px: 2.0, ribbons: many, translucent: tr, pencil: Default::default(), order: vec![(0, 7), (0, 3)] });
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
    w.submit(Job { gen: 1, px: 0.05, ribbons, translucent: flags(true), pencil: flags(true), order: vec![(0, 0), (0, 1)] });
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
        w.submit(WetJob { id, points: n, ribbon: stroke(n), px: 0.5 });
    }
    let end = Instant::now() + Duration::from_secs(20);
    let mut last = None;
    while Instant::now() < end {
        if let Some(d) = w.finished() {
            last = Some((d.id, d.points, d.coverage.width));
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
