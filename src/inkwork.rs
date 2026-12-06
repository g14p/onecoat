// SPDX-License-Identifier: GPL-3.0-or-later
//! Builds stroke shapes off the UI thread: the anti-aliased mesh for opaque ink, the union coverage
//! image for translucent ink, graphite for pencil. Building them while drawing made a frame stall
//! each time new handwriting scrolled into view; now the window only ever draws what is ready. The
//! strokes of a job are built by several threads at once, nearest first.

use crate::ink::{aa_mesh, coverage, AaMesh, Coverage, Ribbon};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub enum Built {
    Mesh(AaMesh),
    Coverage(Coverage),
    /// A pencil stroke for the graphics card to draw (see gpupencil.rs).
    Plan(Box<crate::pencil::Plan>),
}

/// Per page, per item; each page shared on its own, so an edit replaces only the pages it touched.
pub type Pages<T> = Arc<Vec<Arc<Vec<T>>>>;

/// Build the strokes in [order] (page, item) at [px] content px per screen pixel.
pub struct Job {
    pub gen: u64,
    pub px: f32,
    pub ribbons: Pages<Option<Ribbon>>,
    pub translucent: Pages<bool>,
    /// Drawn as pencil: graphite (pencil.rs), never finer than [crate::pencil::FINEST].
    pub pencil: Pages<bool>,
    pub order: Vec<(usize, usize)>,
    /// Pencil is drawn on the graphics card: only its [crate::pencil::Plan] is made here.
    pub gpu: bool,
}

pub struct Done {
    pub gen: u64,
    pub px: f32,
    pub page: usize,
    pub item: usize,
    pub built: Built,
}

pub struct InkWorker {
    jobs: Sender<Job>,
    done: Receiver<Done>,
    current: Arc<AtomicU64>,
}

impl InkWorker {
    /// [progress] is called (from the workers) whenever new shapes are ready to draw.
    /// One core is left to the window; the others build.
    pub fn start(progress: impl Fn() + Send + Sync + 'static) -> InkWorker {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(1);
        InkWorker::with_threads(threads, progress)
    }

    /// As [start], with [threads] building at once (at least one).
    pub fn with_threads(threads: usize, progress: impl Fn() + Send + Sync + 'static) -> InkWorker {
        let threads = threads.max(1);
        let (jobs, rx): (Sender<Job>, Receiver<Job>) = channel();
        let (tx, done) = channel();
        let current = Arc::new(AtomicU64::new(0));
        let cur = current.clone();
        std::thread::Builder::new()
            .name("onecoat-ink".into())
            .spawn(move || {
                while let Ok(mut job) = rx.recv() {
                    // Only the newest job matters.
                    while let Ok(newer) = rx.try_recv() {
                        job = newer;
                    }
                    // The strokes are taken in order, nearest first, by several threads at once.
                    let next = AtomicUsize::new(0);
                    let told = Mutex::new(Instant::now());
                    let gone = AtomicBool::new(false);
                    std::thread::scope(|sc| {
                        for _ in 0..threads.min(job.order.len()) {
                            sc.spawn(|| loop {
                                let k = next.fetch_add(1, Ordering::Relaxed);
                                let Some(&(page, item)) = job.order.get(k) else { break };
                                if cur.load(Ordering::SeqCst) != job.gen || gone.load(Ordering::Relaxed) {
                                    break; // the zoom or the note changed: this work is out of date
                                }
                                let Some(built) = build(&job, page, item) else { continue };
                                if tx.send(Done { gen: job.gen, px: job.px, page, item, built }).is_err() {
                                    gone.store(true, Ordering::Relaxed);
                                    break;
                                }
                                if let Ok(mut t) = told.lock() {
                                    if t.elapsed() > Duration::from_millis(15) {
                                        progress();
                                        *t = Instant::now();
                                    }
                                }
                            });
                        }
                    });
                    if gone.load(Ordering::Relaxed) {
                        return;
                    }
                    progress();
                }
            })
            .expect("cannot start the ink thread");
        InkWorker { jobs, done, current }
    }

    pub fn submit(&self, job: Job) {
        self.current.store(job.gen, Ordering::SeqCst);
        let _ = self.jobs.send(job);
    }

    /// Shapes finished since the last call.
    pub fn finished(&self) -> Vec<Done> {
        self.done.try_iter().collect()
    }
}

/// The shape of stroke [item] on [page] at the job's pixel size; None when there is nothing to draw.
fn build(job: &Job, page: usize, item: usize) -> Option<Built> {
    let r = job.ribbons.get(page)?.get(item)?.as_ref()?;
    let flag = |of: &Pages<bool>| of.get(page).and_then(|p| p.get(item)).copied().unwrap_or(false);
    if flag(&job.pencil) {
        let plan = crate::pencil::pencil_plan(r, job.px.max(crate::pencil::FINEST))?;
        Some(if job.gpu { Built::Plan(Box::new(plan)) } else { Built::Coverage(plan.raster()) })
    } else if flag(&job.translucent) {
        coverage(r, job.px).map(Built::Coverage)
    } else {
        Some(Built::Mesh(aa_mesh(r, job.px)))
    }
}

/// A pencil stroke being drawn, to build as graphite (see [WetWorker]).
pub struct WetJob {
    pub id: u64,
    /// How many of the stroke's points this ribbon is made from.
    pub points: usize,
    pub ribbon: Ribbon,
    pub px: f32,
    /// Drawn on the graphics card: only its plan is made here.
    pub gpu: bool,
}

pub struct WetDone {
    pub id: u64,
    pub points: usize,
    /// A coverage image, or a plan for the graphics card.
    pub built: Built,
}

/// Builds the pencil stroke being drawn, as graphite, on its own thread, so the window shows it
/// live without waiting: it always takes the newest job and drops older ones, and is never held
/// up by the ink worker's backlog.
pub struct WetWorker {
    jobs: Sender<WetJob>,
    done: Receiver<WetDone>,
}

/// Most pixels a stroke being drawn is built with; a larger one is built coarser until it is put
/// down (then the ink worker builds it at full detail).
pub const WET_PIXELS: usize = 3_000_000;

impl WetWorker {
    pub fn start(progress: impl Fn() + Send + 'static) -> WetWorker {
        let (jobs, rx): (Sender<WetJob>, Receiver<WetJob>) = channel();
        let (tx, done) = channel();
        std::thread::Builder::new()
            .name("onecoat-wet".into())
            .spawn(move || {
                while let Ok(mut job) = rx.recv() {
                    while let Ok(newer) = rx.try_recv() {
                        job = newer;
                    }
                    let Some(plan) = crate::pencil::pencil_plan_wet(&job.ribbon, job.px.max(crate::pencil::FINEST), WET_PIXELS) else { continue };
                    let built = if job.gpu { Built::Plan(Box::new(plan)) } else { Built::Coverage(plan.raster()) };
                    if tx.send(WetDone { id: job.id, points: job.points, built }).is_err() {
                        return;
                    }
                    progress();
                }
            })
            .expect("cannot start the wet ink thread");
        WetWorker { jobs, done }
    }

    pub fn submit(&self, job: WetJob) {
        let _ = self.jobs.send(job);
    }

    /// The newest finished build, if any arrived since the last call.
    pub fn finished(&self) -> Option<WetDone> {
        self.done.try_iter().last()
    }
}
