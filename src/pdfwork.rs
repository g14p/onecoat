// SPDX-License-Identifier: GPL-3.0-or-later
//! Renders PDF pages on threads of their own, so a slow page never stalls the window.
//!
//! Two kinds of work: pages of the note on screen ([Job], newest asked first) and preloading the
//! first pages of other notes ([Preload], in the order given), which only runs when no page on
//! screen is waiting. Several threads render at once, as a page takes tens to hundreds of
//! milliseconds in software.

use crate::note::Note;
use crate::pagepool::Held;
use crate::pdf::PdfDoc;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

/// One page to render for the screen.
pub struct Job {
    /// Which note's PDF and pages ([note_key]).
    pub key: u64,
    pub bytes: Arc<Vec<u8>>,
    pub note_page: usize,
    pub pdf_page: usize,
    pub turn: u8,
    pub width: usize,
    pub height: usize,
}

/// Render the first [pages] pages of the note at [path] ahead of time, at [px_per_pt] pixels per
/// page unit (the zoom it would be shown at).
#[derive(Clone, Debug, PartialEq)]
pub struct Preload {
    pub path: PathBuf,
    pub pages: usize,
    pub px_per_pt: f32,
    /// The pages before this one are done already (it was interrupted).
    pub from: usize,
}

impl Preload {
    pub fn new(path: PathBuf, pages: usize, px_per_pt: f32) -> Preload {
        Preload { path, pages, px_per_pt, from: 0 }
    }
}

/// A rendered page.
pub struct Done {
    pub key: u64,
    pub page: usize,
    pub width: usize,
    pub height: usize,
    /// Made into an image here, off the window's thread (a 16-megapixel page took a frame's time).
    pub image: eframe::egui::ColorImage,
    /// Rendered ahead of time, not asked for by the screen.
    pub preload: bool,
}

/// What a render thread does next.
pub enum Task {
    Show(Job),
    Preload(Preload),
}

/// The work waiting: pages for the screen first, newest first (the page just scrolled to matters
/// more than ones left behind); then preloads, front first.
#[derive(Default)]
pub struct Queue {
    show: VecDeque<Job>,
    preload: VecDeque<Preload>,
}

impl Queue {
    /// Ask for a page; an older ask for the same page is replaced.
    pub fn ask(&mut self, job: Job) {
        self.show.retain(|j| !(j.key == job.key && j.note_page == job.note_page));
        self.show.push_back(job);
    }

    /// Preload these before anything else preloading (the folder just opened).
    pub fn preload_first(&mut self, jobs: Vec<Preload>) {
        self.preload.retain(|p| !jobs.iter().any(|j| j.path == p.path));
        for j in jobs.into_iter().rev() {
            self.preload.push_front(j);
        }
    }

    /// Preload these when everything else is done (notes in other folders).
    pub fn preload_later(&mut self, jobs: Vec<Preload>) {
        for j in jobs {
            if !self.preload.iter().any(|p| p.path == j.path) {
                self.preload.push_back(j);
            }
        }
    }

    pub fn clear_preloads(&mut self) {
        self.preload.clear();
    }

    pub fn take(&mut self) -> Option<Task> {
        self.show.pop_back().map(Task::Show).or_else(|| self.preload.pop_front().map(Task::Preload))
    }

    fn has_show(&self) -> bool {
        !self.show.is_empty()
    }
}

/// The pixel size to render a PDF page of [sw] × [sh] page units shown at [px_per_pt]: in
/// quarter-octave steps of width, so small zoom changes reuse a render, and at most ~16 megapixels.
pub fn render_size(sw: f64, sh: f64, px_per_pt: f32) -> (usize, usize) {
    let want = (sw as f32 * px_per_pt).max(16.0);
    let step = 2f32.powf((want.log2() * 4.0).round() / 4.0);
    let cap = (16_000_000.0 * sw as f32 / sh as f32).sqrt();
    let wpx = step.min(cap).round().max(16.0) as usize;
    let hpx = ((wpx as f64) * sh / sw).round().max(1.0) as usize;
    (wpx, hpx)
}

/// Names a note's PDF renders: its file, its PDF, and which PDF page (and turn) each note page
/// shows, so inserting or removing a page gives new names. Never 0 (that is "no PDF").
pub fn note_key(path: &Path, note: &Note) -> u64 {
    use std::hash::{Hash, Hasher};
    let Some(bytes) = &note.pdf else { return 0 };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    bytes.len().hash(&mut h);
    for chunk in bytes.chunks(4096).step_by(16) {
        chunk[..chunk.len().min(64)].hash(&mut h);
    }
    for p in &note.pages {
        (p.pdf_page, p.pdf_turn).hash(&mut h);
    }
    h.finish().max(1)
}

type Shared = Arc<(Mutex<Queue>, Condvar)>;

pub struct PdfWorker {
    queue: Shared,
    done: Receiver<Done>,
    held: Arc<Mutex<Held>>,
    stop: Arc<AtomicBool>,
}

/// The number of render threads for this machine: one core is left to the window.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1)).clamp(1, 4)
}

impl PdfWorker {
    pub fn start(ctx: eframe::egui::Context, threads: usize) -> PdfWorker {
        let queue: Shared = Arc::default();
        let held: Arc<Mutex<Held>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, done): (Sender<Done>, Receiver<Done>) = channel();
        for i in 0..threads.max(1) {
            let (q, tx, ctx, held, stop) = (queue.clone(), tx.clone(), ctx.clone(), held.clone(), stop.clone());
            std::thread::Builder::new().name(format!("onecoat-pdf-{i}")).spawn(move || run(q, tx, ctx, held, stop)).expect("cannot start a PDF thread");
        }
        PdfWorker { queue, done, held, stop }
    }

    /// The pages already kept (see pagepool.rs), which preloading skips.
    pub fn share_held(&self, held: Held) {
        *self.held.lock().unwrap() = held;
    }

    fn with(&self, f: impl FnOnce(&mut Queue)) {
        let (lock, cv) = &*self.queue;
        f(&mut lock.lock().unwrap());
        cv.notify_all();
    }

    /// Queue [job]; an older job for the same page is replaced.
    pub fn ask(&self, job: Job) {
        self.with(|q| q.ask(job));
    }

    pub fn preload_first(&self, jobs: Vec<Preload>) {
        self.with(|q| q.preload_first(jobs));
    }

    pub fn preload_later(&self, jobs: Vec<Preload>) {
        self.with(|q| q.preload_later(jobs));
    }

    pub fn clear_preloads(&self) {
        self.with(Queue::clear_preloads);
    }

    /// Pages finished since the last call.
    pub fn finished(&self) -> Vec<Done> {
        self.done.try_iter().collect()
    }
}

impl Drop for PdfWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.queue.1.notify_all();
    }
}

/// One render thread: takes work until the worker is dropped. The PDFs it opened last stay open.
fn run(q: Shared, tx: Sender<Done>, ctx: eframe::egui::Context, held: Arc<Mutex<Held>>, stop: Arc<AtomicBool>) {
    let mut open: VecDeque<(u64, PdfDoc)> = VecDeque::new();
    loop {
        let task = {
            let (lock, cv) = &*q;
            let mut jobs = lock.lock().unwrap();
            loop {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(t) = jobs.take() {
                    break t;
                }
                jobs = cv.wait(jobs).unwrap();
            }
        };
        let sent = match task {
            Task::Show(job) => {
                let Some(doc) = doc_for(&mut open, job.key, || job.bytes.to_vec()) else { continue };
                render(doc, &job, false, &tx)
            }
            Task::Preload(p) => preload(&p, &q, &held, &tx, &stop),
        };
        if !sent {
            return; // the window is gone
        }
        ctx.request_repaint();
    }
}

/// The open PDF for [key], opening it from [bytes] when it is not (the last two stay open).
fn doc_for(open: &mut VecDeque<(u64, PdfDoc)>, key: u64, bytes: impl FnOnce() -> Vec<u8>) -> Option<&PdfDoc> {
    match open.iter().position(|o| o.0 == key) {
        Some(i) => {
            let o = open.remove(i).expect("found");
            open.push_front(o);
        }
        None => {
            let doc = PdfDoc::open(bytes()).ok()?;
            open.push_front((key, doc));
            open.truncate(2);
        }
    }
    open.front().map(|o| &o.1)
}

/// Render [job] and send it; false when nobody listens any more.
fn render(doc: &PdfDoc, job: &Job, preload: bool, tx: &Sender<Done>) -> bool {
    match doc.render(job.pdf_page, job.turn, job.width, job.height) {
        Some(r) => tx
            .send(Done { key: job.key, page: job.note_page, width: r.width, height: r.height, image: eframe::egui::ColorImage::from_rgba_premultiplied([r.width, r.height], &r.rgba), preload })
            .is_ok(),
        None => true,
    }
}

/// Read the note and render its first pages that are not held yet. It stops early when pages for
/// the screen are waiting, and the rest of the note is put back to be done after them.
fn preload(p: &Preload, q: &Shared, held: &Arc<Mutex<Held>>, tx: &Sender<Done>, stop: &AtomicBool) -> bool {
    let Ok(note) = Note::open(&p.path) else { return true };
    let Some(bytes) = note.pdf.clone() else { return true };
    let key = note_key(&p.path, &note);
    let held = held.lock().unwrap().clone();
    let mut doc: Option<PdfDoc> = None;
    for (i, page) in note.pages.iter().enumerate().take(p.pages).skip(p.from) {
        let Some(pdf_page) = page.pdf_page else { continue };
        let (sw, sh) = page.source_size();
        let (width, height) = render_size(sw, sh, p.px_per_pt);
        if held.lock().unwrap().contains(&(key, i, width)) {
            continue;
        }
        if stop.load(Ordering::SeqCst) {
            return false;
        }
        if i > p.from && q.0.lock().unwrap().has_show() {
            // The screen waits: the remaining pages of this note go first among the preloads.
            q.0.lock().unwrap().preload_first(vec![Preload { from: i, ..p.clone() }]);
            return true;
        }
        if doc.is_none() {
            doc = PdfDoc::open(bytes.to_vec()).ok();
        }
        let Some(d) = &doc else { return true };
        let job = Job { key, bytes: bytes.clone(), note_page: i, pdf_page, turn: page.pdf_turn, width, height };
        if !render(d, &job, true, tx) {
            return false;
        }
    }
    true
}
