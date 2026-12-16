//! Notes are opened on a thread, so a click never waits for a big note (INTENTIONS 82).
use onecoat_viewer::doc::Doc;
use onecoat_viewer::opener::Opener;
use onecoat_viewer::sync::{History, Mode};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ocv-opener-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write_note(p: &Path, strokes: usize) {
    let items: Vec<_> = (0..strokes).map(|i| json!({"kind": "stroke", "tool": "pen", "config": {"rgba": [0, 0, 0, 255], "base_width": 3.0}, "samples": [[10.0, i as f64, 0.5], [50.0, i as f64, 0.5]]})).collect();
    let d = Doc { manifest: std::sync::Arc::new(json!({"format": "xnote", "version": 1, "created": "2026-03-01T09:00:00Z", "pages": [{"width": 1240, "height": 1754, "pdf_page": null, "items": items}]})), entries: vec![] };
    std::fs::write(p, d.to_bytes().unwrap()).unwrap();
}

/// Everything the opener finishes within [ms].
fn wait(o: &mut Opener, n: usize, ms: u64) -> Vec<(PathBuf, Result<usize, String>)> {
    let end = Instant::now() + Duration::from_millis(ms);
    let mut got = vec![];
    while got.len() < n && Instant::now() < end {
        got.extend(o.finished().into_iter().map(|d| (d.path, d.session.map(|s| s.doc().items(0).len()))));
        std::thread::sleep(Duration::from_millis(2));
    }
    got
}

fn opener(hist: &Path) -> Opener {
    let hist = hist.to_path_buf();
    Opener::with_history(move |p: &Path| History::at(hist.join(p.file_name().unwrap())))
}

#[test]
fn a_note_is_opened_on_a_thread_and_handed_over_once() {
    let d = dir("one");
    let p = d.join("A.xnote");
    write_note(&p, 3);
    let mut o = opener(&d.join("hist"));
    let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let w = woken.clone();
    o.on_done(move || {
        w.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    assert!(o.ask(&p, Mode::Smart));
    assert!(o.busy_with(&p));
    assert!(!o.ask(&p, Mode::Smart), "asked once while it is being opened");
    let got = wait(&mut o, 1, 5000);
    assert_eq!(got, [(p.clone(), Ok(3))]);
    assert_eq!(woken.load(std::sync::atomic::Ordering::SeqCst), 1, "the window is woken");
    assert!(!o.busy_with(&p));
    assert!(o.finished().is_empty());
}

#[test]
fn a_file_that_is_not_a_note_comes_back_as_an_error() {
    let d = dir("bad");
    let p = d.join("B.xnote");
    std::fs::write(&p, b"half a zip").unwrap();
    let mut o = opener(&d.join("hist"));
    o.ask(&p, Mode::Smart);
    let got = wait(&mut o, 1, 5000);
    assert_eq!(got.len(), 1);
    assert!(got[0].1.is_err());
}

#[test]
fn several_notes_are_opened_side_by_side() {
    let d = dir("many");
    let paths: Vec<PathBuf> = (0..4).map(|i| d.join(format!("N{i}.xnote"))).collect();
    for (i, p) in paths.iter().enumerate() {
        write_note(p, i + 1);
    }
    let mut o = opener(&d.join("hist"));
    for p in &paths {
        o.ask(p, Mode::Smart);
    }
    let mut got = wait(&mut o, 4, 5000);
    got.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(got, paths.iter().enumerate().map(|(i, p)| (p.clone(), Ok(i + 1))).collect::<Vec<_>>());
}

#[test]
fn waiting_briefly_hands_over_a_small_note_at_once() {
    let d = dir("brief");
    let p = d.join("S.xnote");
    write_note(&p, 1);
    let mut o = opener(&d.join("hist"));
    o.ask(&p, Mode::Smart);
    let s = o.wait_for(&p, Duration::from_secs(5)).expect("opened within the wait");
    assert_eq!(s.session.unwrap().doc().items(0).len(), 1);
    assert!(!o.busy_with(&p));
}

#[test]
fn what_showing_a_note_needs_is_made_on_the_thread_too() {
    let d = dir("prepare");
    let p = d.join("P.xnote");
    write_note(&p, 5);
    let mut o = opener(&d.join("hist"));
    o.prepare_with(|s| Box::new(s.doc().items(0).len() * 10));
    o.ask(&p, Mode::Smart);
    let got = o.wait_for(&p, Duration::from_secs(5)).unwrap();
    assert_eq!(*got.prepared.unwrap().downcast::<usize>().unwrap(), 50);
}
