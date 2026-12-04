// SPDX-License-Identifier: GPL-3.0-or-later
//! Builds stroke shapes off the UI thread: the anti-aliased mesh for opaque ink, the union coverage
//! image for translucent ink. Building them while drawing made a frame stall each time new
//! handwriting scrolled into view; now the window only ever draws what is ready.

use crate::ink::{aa_mesh, coverage, AaMesh, Coverage, Ribbon};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub enum Built {
    Mesh(AaMesh),
    Coverage(Coverage),
}

/// Per page, per item; each page shared on its own, so an edit replaces only the pages it touched.
pub type Pages<T> = Arc<Vec<Arc<Vec<T>>>>;

/// Build the strokes in [order] (page, item) at [px] content px per screen pixel.
pub struct Job {
    pub gen: u64,
    pub px: f32,
    pub ribbons: Pages<Option<Ribbon>>,
    pub translucent: Pages<bool>,
    /// Drawn as pencil: the coverage thinned by the paper grain (pencil.rs).
    pub pencil: Pages<bool>,
    pub order: Vec<(usize, usize)>,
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
    /// [progress] is called (from the worker) whenever new shapes are ready to draw.
    pub fn start(progress: impl Fn() + Send + 'static) -> InkWorker {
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
                    let mut told = Instant::now();
                    for &(page, item) in &job.order {
                        if cur.load(Ordering::SeqCst) != job.gen {
                            break; // the zoom or the note changed: this work is out of date
                        }
                        let Some(Some(r)) = job.ribbons.get(page).and_then(|p| p.get(item)) else { continue };
                        let translucent = job.translucent.get(page).and_then(|p| p.get(item)).copied().unwrap_or(false);
                        let pencil = job.pencil.get(page).and_then(|p| p.get(item)).copied().unwrap_or(false);
                        let built = if translucent || pencil {
                            match coverage(r, job.px) {
                                Some(mut c) => {
                                    if pencil {
                                        crate::pencil::grain_on(&mut c);
                                    }
                                    Built::Coverage(c)
                                }
                                None => continue,
                            }
                        } else {
                            Built::Mesh(aa_mesh(r, job.px))
                        };
                        if tx.send(Done { gen: job.gen, px: job.px, page, item, built }).is_err() {
                            return;
                        }
                        if told.elapsed() > Duration::from_millis(15) {
                            progress();
                            told = Instant::now();
                        }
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
