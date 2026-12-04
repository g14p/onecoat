//! Stroke shapes are built on a background thread, in the order asked, and outdated work is dropped.

use onecoat_viewer::ink::{ribbon, Ribbon};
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
    assert_eq!(got.iter().map(|g| (g.0, g.1)).collect::<Vec<_>>(), order, "in priority order");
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
    assert_eq!(got.iter().map(|g| g.1).collect::<Vec<_>>(), vec![7, 3]);
    std::thread::sleep(Duration::from_millis(300));
    let stale = w.finished().into_iter().filter(|d| d.gen == 1).count();
    assert!(stale < 400, "the old job stopped early ({stale} of 400 built)");
}
