//! The PDF render threads (pdfwork.rs): pages of the note on screen first, newest asked first;
//! preloading notes of a folder only in the time left over; the size a page is rendered at.

use onecoat_viewer::note::Note;
use onecoat_viewer::pdfwork::{note_key, render_size, Job, PdfWorker, Preload, Queue, Task};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn job(key: u64, page: usize, width: usize) -> Job {
    Job { key, bytes: Default::default(), note_page: page, pdf_page: page, turn: 0, width, height: width }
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
    w.ask(Job { key, bytes: n.pdf.clone().unwrap(), note_page: 1, pdf_page: 1, turn: 1, width: 80, height: 60 });
    let got = collect(&w, 1);
    assert_eq!(got.len(), 1);
    assert!(!got[0].preload && got[0].page == 1 && got[0].width == 80 && got[0].height == 60);
}
