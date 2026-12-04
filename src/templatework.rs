// SPDX-License-Identifier: GPL-3.0-or-later
//! Paints page templates on a thread of their own, so a cover's photo never stalls the window.

use crate::template::{PageSpec, Template};
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

/// One page to paint.
pub struct Job {
    /// Which version of which note the page belongs to; stale results are dropped by the caller.
    pub key: u64,
    pub page: usize,
    pub template: Arc<Template>,
    pub spec: PageSpec,
    /// Pixels per millimetre.
    pub scale: f64,
    /// The pixel width asked for, handed back so the caller can match the result to the request.
    pub width: usize,
}

/// A painted page template covering the page's whole paper.
pub struct Done {
    pub key: u64,
    pub page: usize,
    pub asked: usize,
    pub width: usize,
    pub height: usize,
    /// Made into an image here, off the window's thread (a 16-megapixel page took a frame's time).
    pub image: eframe::egui::ColorImage,
}

pub struct TemplateWorker {
    queue: Arc<(Mutex<VecDeque<Job>>, Condvar)>,
    done: Receiver<Done>,
}

impl TemplateWorker {
    pub fn start(ctx: eframe::egui::Context) -> TemplateWorker {
        let queue: Arc<(Mutex<VecDeque<Job>>, Condvar)> = Arc::default();
        let (tx, done): (Sender<Done>, Receiver<Done>) = channel();
        let q = queue.clone();
        std::thread::Builder::new()
            .name("onecoat-template".into())
            .spawn(move || loop {
                let job = {
                    let (lock, cv) = &*q;
                    let mut jobs = lock.lock().unwrap();
                    while jobs.is_empty() {
                        jobs = cv.wait(jobs).unwrap();
                    }
                    // Newest first: the page just scrolled to matters more than ones left behind.
                    jobs.pop_back().unwrap()
                };
                if let Some(r) = job.template.render(&job.spec, job.scale) {
                    if tx.send(Done { key: job.key, page: job.page, asked: job.width, width: r.width, height: r.height, image: eframe::egui::ColorImage::from_rgba_premultiplied([r.width, r.height], &r.rgba) }).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            })
            .expect("cannot start the template thread");
        TemplateWorker { queue, done }
    }

    /// Queue [job]; an older job for the same page is replaced.
    pub fn ask(&self, job: Job) {
        let (lock, cv) = &*self.queue;
        let mut jobs = lock.lock().unwrap();
        jobs.retain(|j| !(j.key == job.key && j.page == job.page));
        jobs.push_back(job);
        cv.notify_one();
    }

    /// Pages finished since the last call.
    pub fn finished(&self) -> Vec<Done> {
        self.done.try_iter().collect()
    }
}
