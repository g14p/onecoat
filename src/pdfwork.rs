// SPDX-License-Identifier: GPL-3.0-or-later
//! Renders PDF pages on threads of their own, so a slow page never stalls the window.
//!
//! Three kinds of work: pages of the note on screen ([Job], newest asked first); pages of the
//! open note around the one in view, rendered ahead ([Queue::set_ahead], see [ahead_order]); and
//! preloading the first pages of other notes ([Preload], in the order given). Each runs only when
//! nothing before it waits. Several threads render at once, as a page takes tens to hundreds of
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
    /// A quick low-res render, shown until the sharp one is there; it never replaces a sharper
    /// render (INTENTIONS 80).
    pub low: bool,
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
    /// Rendered ahead of time for another note, not asked for by the screen.
    pub preload: bool,
    /// A page of the open note rendered ahead, near the one in view.
    pub ahead: bool,
    /// A quick low-res render ([Job::low]).
    pub low: bool,
}

/// A low-res render is this many times narrower than the sharp one (a sixteenth of the pixels).
pub const LOW_RES: f32 = 4.0;
/// The pages nearest the one in view that get a low-res render ahead, before any sharp one.
pub const LOW_PAGES: usize = 100;

/// The pixel size of a quick low-res render of a page that is shown at [px_per_pt] (see
/// [render_size]): a quarter as wide, at least 64 px.
pub fn low_size(sw: f64, sh: f64, px_per_pt: f32) -> (usize, usize) {
    render_size(sw, sh, (px_per_pt / LOW_RES).max(64.0 / sw.max(1.0) as f32))
}

/// What to render ahead while page [current] of [pages] is in view, as (page, low-res): the
/// [LOW_PAGES] nearest pages low-res first (they come quickly, so paging fast shows something
/// at once), then up to [max_sharp] pages sharp, both nearest first ([ahead_order]).
pub fn ahead_plan(current: usize, pages: usize, max_sharp: usize) -> Vec<(usize, bool)> {
    let mut out: Vec<(usize, bool)> = ahead_order(current, pages, LOW_PAGES).into_iter().map(|p| (p, true)).collect();
    out.extend(ahead_order(current, pages, max_sharp).into_iter().map(|p| (p, false)));
    out
}

/// How many pages the open note renders ahead of the one in view: the next ones first.
pub const AHEAD_NEXT: usize = 10;
/// Then this many before it (paging back).
pub const AHEAD_BACK: usize = 3;

/// The pages of a note of [pages] pages to render ahead while page [current] is in view, at most
/// [max]: the next [AHEAD_NEXT], then the [AHEAD_BACK] before it, then the rest outward by
/// distance (after before before), so the whole note gets done, nearest first.
pub fn ahead_order(current: usize, pages: usize, max: usize) -> Vec<usize> {
    // Right after a note switch the page in view can still be one of the old note's: take its
    // last page then (owner's crash, "the len is 26 but the index is 37").
    if pages == 0 {
        return vec![];
    }
    let current = current.min(pages - 1);
    let mut out: Vec<usize> = (current + 1..pages).take(AHEAD_NEXT).collect();
    out.extend((0..current).rev().take(AHEAD_BACK));
    let (mut after, mut before) = (current + AHEAD_NEXT + 1, current.checked_sub(AHEAD_BACK + 1));
    while after < pages || before.is_some() {
        if after < pages {
            out.push(after);
            after += 1;
        }
        if let Some(b) = before {
            out.push(b);
            before = b.checked_sub(1);
        }
    }
    out.truncate(max);
    out
}

/// How many pages of [page_bytes] each may be rendered ahead: at most half of the [budget] the
/// renders are kept in, so pages already seen are not pushed out; at least one.
pub fn ahead_count(page_bytes: usize, budget: usize) -> usize {
    (budget / 2 / page_bytes.max(1)).max(1)
}

/// What a render thread does next.
pub enum Task {
    Show(Job),
    Ahead(Job),
    Preload(Preload),
}

/// The work waiting: pages for the screen first, newest first (the page just scrolled to matters
/// more than ones left behind); then preloads, front first.
#[derive(Default)]
pub struct Queue {
    show: VecDeque<Job>,
    ahead: VecDeque<Job>,
    preload: VecDeque<Preload>,
}

impl Queue {
    /// Ask for a page; an older ask for the same page is replaced, unless one is low-res and
    /// the other not (a page waiting gets both: the low one, asked last, comes first).
    pub fn ask(&mut self, job: Job) {
        self.show.retain(|j| !(j.key == job.key && j.note_page == job.note_page && j.low == job.low));
        self.show.push_back(job);
    }

    /// Forget the asks for pages no longer on screen ([on_screen]: key and note page), so
    /// paging fast does not leave the renderer behind on pages scrolled past. Returns what was
    /// dropped: (key, note page, width).
    pub fn keep_shown(&mut self, on_screen: &std::collections::HashSet<(u64, usize)>) -> Vec<(u64, usize, usize)> {
        let mut dropped = vec![];
        self.show.retain(|j| {
            let keep = on_screen.contains(&(j.key, j.note_page));
            if !keep {
                dropped.push((j.key, j.note_page, j.width));
            }
            keep
        });
        dropped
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

    /// The pages to render ahead, nearest first; they replace the ones asked before (the page in
    /// view moved on).
    pub fn set_ahead(&mut self, jobs: Vec<Job>) {
        self.ahead = jobs.into();
    }

    pub fn take(&mut self) -> Option<Task> {
        self.show
            .pop_back()
            .map(Task::Show)
            .or_else(|| self.ahead.pop_front().map(Task::Ahead))
            .or_else(|| self.preload.pop_front().map(Task::Preload))
    }

    /// Pages of the open note wait (for the screen or ahead): a preload of another note gives way.
    fn has_show(&self) -> bool {
        !self.show.is_empty() || !self.ahead.is_empty()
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

    /// Render these pages of the open note ahead (see [Queue::set_ahead]); pages already kept
    /// are skipped.
    pub fn set_ahead(&self, jobs: Vec<Job>) {
        self.with(|q| q.set_ahead(jobs));
    }

    /// See [Queue::keep_shown].
    pub fn keep_shown(&self, on_screen: &std::collections::HashSet<(u64, usize)>) -> Vec<(u64, usize, usize)> {
        let (lock, _) = &*self.queue;
        lock.lock().unwrap().keep_shown(on_screen)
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
                render(doc, &job, Kind::Show, &tx)
            }
            Task::Ahead(job) => {
                if held.lock().unwrap().lock().unwrap().contains(&(job.key, job.note_page, job.width)) {
                    continue;
                }
                let Some(doc) = doc_for(&mut open, job.key, || job.bytes.to_vec()) else { continue };
                render(doc, &job, Kind::Ahead, &tx)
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

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Show,
    Ahead,
    Preload,
}

/// Render [job] and send it; false when nobody listens any more.
fn render(doc: &PdfDoc, job: &Job, kind: Kind, tx: &Sender<Done>) -> bool {
    match doc.render(job.pdf_page, job.turn, job.width, job.height) {
        Some(r) => tx
            .send(Done {
                key: job.key,
                page: job.note_page,
                width: r.width,
                height: r.height,
                image: eframe::egui::ColorImage::from_rgba_premultiplied([r.width, r.height], &r.rgba),
                preload: kind == Kind::Preload,
                ahead: kind == Kind::Ahead,
                low: job.low,
            })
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
            // The open note waits: the remaining pages of this note go first among the preloads.
            q.0.lock().unwrap().preload_first(vec![Preload { from: i, ..p.clone() }]);
            return true;
        }
        if doc.is_none() {
            doc = PdfDoc::open(bytes.to_vec()).ok();
        }
        let Some(d) = &doc else { return true };
        let job = Job { key, bytes: bytes.clone(), note_page: i, pdf_page, turn: page.pdf_turn, width, height, low: false };
        if !render(d, &job, Kind::Preload, tx) {
            return false;
        }
    }
    true
}
