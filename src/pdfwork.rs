// SPDX-License-Identifier: GPL-3.0-or-later
//! Renders PDF pages on a thread of its own, so a slow page never stalls the window.

use crate::pdf::PdfDoc;
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

/// One page to render.
pub struct Job {
    /// Which note's PDF (see `pdf_key` in app.rs).
    pub key: u64,
    pub bytes: Arc<Vec<u8>>,
    pub note_page: usize,
    pub pdf_page: usize,
    pub turn: u8,
    pub width: usize,
    pub height: usize,
}

/// A rendered page.
pub struct Done {
    pub key: u64,
    pub page: usize,
    pub width: usize,
    pub height: usize,
    /// Made into an image here, off the window's thread (a 16-megapixel page took a frame's time).
    pub image: eframe::egui::ColorImage,
}

pub struct PdfWorker {
    queue: Arc<(Mutex<VecDeque<Job>>, Condvar)>,
    done: Receiver<Done>,
}

impl PdfWorker {
    pub fn start(ctx: eframe::egui::Context) -> PdfWorker {
        let queue: Arc<(Mutex<VecDeque<Job>>, Condvar)> = Arc::default();
        let (tx, done): (Sender<Done>, Receiver<Done>) = channel();
        let q = queue.clone();
        std::thread::Builder::new()
            .name("onecoat-pdf".into())
            .spawn(move || {
                let mut open: Option<(u64, PdfDoc)> = None;
                loop {
                    let job = {
                        let (lock, cv) = &*q;
                        let mut jobs = lock.lock().unwrap();
                        while jobs.is_empty() {
                            jobs = cv.wait(jobs).unwrap();
                        }
                        // Newest first: the page just scrolled to matters more than ones left behind.
                        jobs.pop_back().unwrap()
                    };
                    if open.as_ref().map(|o| o.0) != Some(job.key) {
                        open = PdfDoc::open(job.bytes.to_vec()).ok().map(|d| (job.key, d));
                    }
                    let Some((_, doc)) = &open else { continue };
                    if let Some(r) = doc.render(job.pdf_page, job.turn, job.width, job.height) {
                        if tx.send(Done { key: job.key, page: job.note_page, width: r.width, height: r.height, image: eframe::egui::ColorImage::from_rgba_premultiplied([r.width, r.height], &r.rgba) }).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                    }
                }
            })
            .expect("cannot start the PDF thread");
        PdfWorker { queue, done }
    }

    /// Queue [job]; an older job for the same page is replaced.
    pub fn ask(&self, job: Job) {
        let (lock, cv) = &*self.queue;
        let mut jobs = lock.lock().unwrap();
        jobs.retain(|j| !(j.key == job.key && j.note_page == job.note_page));
        jobs.push_back(job);
        cv.notify_one();
    }

    /// Pages finished since the last call.
    pub fn finished(&self) -> Vec<Done> {
        self.done.try_iter().collect()
    }
}
