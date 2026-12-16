//! The PDF render threads (pdfwork.rs): pages of the note on screen first, newest asked first;
//! preloading notes of a folder only in the time left over; the size a page is rendered at.

use onecoat_viewer::note::Note;
use onecoat_viewer::pdfwork::{ahead_count, ahead_order, ahead_plan, low_size, note_key, render_size, Job, PdfWorker, Preload, Queue, Task, LOW_PAGES};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn job(key: u64, page: usize, width: usize) -> Job {
    Job { key, bytes: Default::default(), note_page: page, pdf_page: page, turn: 0, width, height: width, low: false }
}

fn pre(name: &str, pages: usize) -> Preload {
    Preload::new(PathBuf::from(name), pages, 1.0)
}

fn order(q: &mut Queue) -> Vec<String> {
    let mut out = vec![];
    while let Some(t) = q.take() {
        out.push(match t {
            Task::Show(j) => format!("show {} {}", j.key, j.note_page),
            Task::Preload(p) => format!("pre {}", p.path.display()),
            Task::Ahead(j) => format!("ahead {} {}", j.key, j.note_page),
        });
    }
    out
}

#[test]
fn pages_on_screen_come_before_preloads_newest_first() {
    let mut q = Queue::default();
    q.preload_first(vec![pre("a", 4), pre("b", 4)]);
    q.ask(job(1, 0, 100));
    q.ask(job(1, 1, 100));
    assert_eq!(order(&mut q), ["show 1 1", "show 1 0", "pre a", "pre b"]);
}

#[test]
fn asking_again_for_a_page_replaces_the_older_ask() {
    let mut q = Queue::default();
    q.ask(job(1, 0, 100));
    q.ask(job(1, 0, 200));
    let Some(Task::Show(j)) = q.take() else { panic!() };
    assert_eq!(j.width, 200);
    assert!(q.take().is_none());
}

#[test]
fn the_current_folder_goes_before_the_subfolders() {
    let mut q = Queue::default();
    // File → Open: the folder shown, then the first page of every note in the subfolders.
    q.preload_first(vec![pre("top/x", 4)]);
    q.preload_later(vec![pre("sub/a", 1), pre("sub/b", 1)]);
    // Another folder is clicked: its notes go first; one of them was queued for its first page.
    q.preload_first(vec![pre("sub/b", 4), pre("sub/c", 4)]);
    assert_eq!(order(&mut q), ["pre sub/b", "pre sub/c", "pre top/x", "pre sub/a"]);
}

#[test]
fn a_new_folder_opened_forgets_the_old_ones_preloads() {
    let mut q = Queue::default();
    q.preload_first(vec![pre("old/a", 4)]);
    q.ask(job(1, 0, 100));
    q.clear_preloads();
    q.preload_first(vec![pre("new/a", 4)]);
    assert_eq!(order(&mut q), ["show 1 0", "pre new/a"], "pages on screen stay asked");
}

#[test]
fn render_size_follows_the_zoom_in_quarter_octaves_and_stays_bounded() {
    let (w, h) = render_size(600.0, 800.0, 2.0);
    assert!((1100..=1300).contains(&w) && (h as f64 / w as f64 - 800.0 / 600.0).abs() < 0.01, "{w}x{h}");
    assert_eq!(render_size(600.0, 800.0, 2.0), render_size(600.0, 800.0, 2.05), "small zoom changes reuse the render");
    let (w, h) = render_size(600.0, 800.0, 100.0);
    assert!(w * h <= 16_500_000, "at most ~16 megapixels: {w}x{h}");
    assert!(render_size(600.0, 800.0, 0.0001).0 >= 16);
}

#[test]
fn the_key_changes_when_the_pages_shown_change() {
    let path = PathBuf::from(format!("{FIX}/pdf.xnote"));
    let mut n = Note::open(&path).unwrap();
    let k = note_key(&path, &n);
    assert_ne!(k, 0);
    assert_eq!(note_key(&path, &Note::open(&path).unwrap()), k, "the same note, the same key");
    n.pages.insert(0, n.pages[2].clone());
    assert_ne!(note_key(&path, &n), k, "a page inserted moves every page's render");
    assert_ne!(note_key(&PathBuf::from("/elsewhere.xnote"), &Note::open(&path).unwrap()), k);
}

fn collect(w: &PdfWorker, n: usize) -> Vec<onecoat_viewer::pdfwork::Done> {
    let mut got = vec![];
    let t = Instant::now();
    while got.len() < n && t.elapsed() < Duration::from_secs(20) {
        got.extend(w.finished());
        std::thread::sleep(Duration::from_millis(5));
    }
    got
}

#[test]
fn a_folder_preload_renders_the_first_pages_of_its_notes() {
    let w = PdfWorker::start(eframe::egui::Context::default(), 2);
    let path = PathBuf::from(format!("{FIX}/pdf.xnote"));
    w.preload_first(vec![Preload::new(path.clone(), 4, 0.5), Preload::new(format!("{FIX}/basic.xnote").into(), 4, 0.5)]);
    // pdf.xnote has three pages, two of them showing a PDF page; basic.xnote has no PDF.
    let mut got = collect(&w, 2);
    std::thread::sleep(Duration::from_millis(200));
    got.extend(w.finished());
    let key = note_key(&path, &Note::open(&path).unwrap());
    let mut pages: Vec<usize> = got.iter().map(|d| d.page).collect();
    pages.sort();
    assert_eq!(pages, [0, 1]);
    assert!(got.iter().all(|d| d.key == key && d.preload && d.image.width() == d.width && d.image.height() == d.height));
}

#[test]
fn preload_skips_pages_already_held() {
    let w = PdfWorker::start(eframe::egui::Context::default(), 1);
    let path = PathBuf::from(format!("{FIX}/pdf.xnote"));
    let n = Note::open(&path).unwrap();
    let key = note_key(&path, &n);
    let (sw, sh) = n.pages[0].source_size();
    let held = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashSet::from([(key, 0usize, render_size(sw, sh, 0.5).0)])));
    w.share_held(held);
    w.preload_first(vec![Preload::new(path, 1, 0.5)]);
    std::thread::sleep(Duration::from_millis(500));
    assert!(w.finished().is_empty(), "page 0 at this size is already kept");
}

#[test]
fn a_page_asked_for_the_screen_is_rendered() {
    let w = PdfWorker::start(eframe::egui::Context::default(), 3);
    let path = PathBuf::from(format!("{FIX}/pdf.xnote"));
    let n = Note::open(&path).unwrap();
    let key = note_key(&path, &n);
    w.ask(Job { key, bytes: n.pdf.clone().unwrap(), note_page: 1, pdf_page: 1, turn: 1, width: 80, height: 60, low: false });
    let got = collect(&w, 1);
    assert_eq!(got.len(), 1);
    assert!(!got[0].preload && got[0].page == 1 && got[0].width == 80 && got[0].height == 60);
}

#[test]
fn ahead_the_next_ten_pages_go_first_then_three_back_then_outward() {
    // Resting on page 50 of 200 (counted from 0).
    let o = ahead_order(50, 200, 200);
    assert_eq!(&o[..10], &[51, 52, 53, 54, 55, 56, 57, 58, 59, 60]);
    assert_eq!(&o[10..13], &[49, 48, 47]);
    assert_eq!(&o[13..17], &[61, 46, 62, 45]);
    // Every other page once, never the current one: the whole PDF, nearest first.
    let mut all = o.clone();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 199);
    assert!(!o.contains(&50));
    // At the ends and capped.
    assert_eq!(ahead_order(198, 200, 200)[..3], [199, 197, 196]);
    assert_eq!(ahead_order(0, 3, 200), [1, 2]);
    assert_eq!(ahead_order(10, 200, 5), [11, 12, 13, 14, 15]);
    assert!(ahead_order(0, 1, 10).is_empty());
}

#[test]
fn ahead_takes_at_most_half_the_memory() {
    // A page of 1000 × 1400 px is 5.6 MB: 1 GiB holds about 95 of them ahead.
    let n = ahead_count(1000 * 1400 * 4, 1 << 30);
    assert!((90..=100).contains(&n), "{n}");
    // Small pages: the whole 200-page PDF; enormous pages: still the next one or two.
    assert!(ahead_count(300 * 400 * 4, 1 << 30) >= 200);
    assert!(ahead_count(16_000_000 * 4, 1 << 30) >= 1);
}

#[test]
fn pages_ahead_come_after_the_screen_and_before_other_notes_and_are_replaced() {
    let mut q = Queue::default();
    q.preload_first(vec![pre("a", 4)]);
    q.set_ahead(vec![job(1, 5, 100), job(1, 6, 100)]);
    q.set_ahead(vec![job(1, 8, 100), job(1, 9, 100)]);
    q.ask(job(1, 7, 100));
    assert_eq!(order(&mut q), ["show 1 7", "ahead 1 8", "ahead 1 9", "pre a"]);
}

#[test]
fn a_page_ahead_is_rendered_and_marked_as_ahead() {
    let note = Note::open(PathBuf::from(FIX).join("pdf.xnote")).unwrap();
    let bytes = note.pdf.clone().unwrap();
    let w = PdfWorker::start(eframe::egui::Context::default(), 1);
    w.set_ahead(vec![Job { key: 7, bytes, note_page: 0, pdf_page: 0, turn: 0, width: 60, height: 80, low: false }]);
    let done = collect(&w, 1);
    assert_eq!(done.len(), 1);
    assert!(done[0].ahead && !done[0].preload);
}

fn low(key: u64, page: usize, width: usize) -> Job {
    Job { low: true, ..job(key, page, width) }
}

#[test]
fn a_page_on_screen_gets_a_quick_low_res_render_before_its_sharp_one() {
    // INTENTIONS 80: both are kept (different widths); the low one is taken first.
    let mut q = Queue::default();
    q.ask(job(1, 4, 800));
    q.ask(low(1, 4, 200));
    assert_eq!(order(&mut q), ["show 1 4", "show 1 4"]);
    let mut q = Queue::default();
    q.ask(job(1, 4, 800));
    q.ask(low(1, 4, 200));
    match q.take() {
        Some(Task::Show(j)) => assert!(j.low && j.width == 200),
        _ => panic!("the low one first"),
    }
}

#[test]
fn pages_scrolled_past_are_not_rendered_for_the_screen() {
    let mut q = Queue::default();
    for p in 0..5 {
        q.ask(job(1, p, 800));
    }
    let on_screen: std::collections::HashSet<(u64, usize)> = [(1, 4)].into();
    let mut dropped = q.keep_shown(&on_screen);
    dropped.sort();
    assert_eq!(dropped, [(1, 0, 800), (1, 1, 800), (1, 2, 800), (1, 3, 800)]);
    assert_eq!(order(&mut q), ["show 1 4"]);
}

#[test]
fn ahead_the_nearest_hundred_pages_come_low_res_first_then_sharp() {
    let plan = ahead_plan(50, 300, 400);
    let lows: Vec<usize> = plan.iter().filter(|(_, l)| *l).map(|(p, _)| *p).collect();
    let sharps: Vec<usize> = plan.iter().filter(|(_, l)| !*l).map(|(p, _)| *p).collect();
    assert_eq!(lows.len(), LOW_PAGES);
    assert_eq!(&lows[..10], &ahead_order(50, 300, 10)[..], "nearest first, as for sharp ones");
    assert!(plan[..LOW_PAGES].iter().all(|(_, l)| *l), "all the low ones before any sharp one");
    assert_eq!(sharps, ahead_order(50, 300, 400));
    // Sharp ones only as far as the memory allows; low ones still the nearest hundred.
    assert_eq!(ahead_plan(50, 300, 20).iter().filter(|(_, l)| !*l).count(), 20);
    // A low render is a quarter as wide: a sixteenth of the pixels.
    let (w, _) = render_size(595.0, 842.0, 1.5);
    let (lw, lh) = low_size(595.0, 842.0, 1.5);
    assert!(lw * 4 <= w + 8 && lw * 4 >= w - 8 && lw >= 64, "{w} {lw}");
    assert!(lh > lw);
}

/// Right after switching from a long note to a shorter one, the page in view can still be one of
/// the old note's (owner's crash: "the len is 26 but the index is 37"). Rendering ahead then only
/// asks for pages the note has.
#[test]
fn a_page_in_view_past_the_end_asks_only_for_pages_the_note_has() {
    for (current, pages) in [(37, 26), (26, 26), (5, 0), (100, 1)] {
        let o = ahead_order(current, pages, 200);
        assert!(o.iter().all(|&p| p < pages), "{current} of {pages}: {o:?}");
        let plan = ahead_plan(current, pages, 200);
        assert!(plan.iter().all(|&(p, _)| p < pages), "{current} of {pages}: {plan:?}");
    }
    assert_eq!(ahead_order(37, 26, 200).len(), 25, "the last page is taken as the one in view");
}
