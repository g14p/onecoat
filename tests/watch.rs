//! Auto-refresh: change events, with polling for cloud mounts that send none.

use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use onecoat_viewer::watch::{Mode, Watch};

fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("xv-watch-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn wait_for(count: &AtomicUsize, at_least: usize, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if count.load(Ordering::SeqCst) >= at_least {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn start(dir: &std::path::Path, mode: Mode) -> (Watch, Arc<AtomicUsize>) {
    let n = Arc::new(AtomicUsize::new(0));
    let m = n.clone();
    let w = Watch::start(dir, mode, Duration::from_millis(200), move || {
        m.fetch_add(1, Ordering::SeqCst);
    });
    (w, n)
}

#[test]
fn events_trigger_a_refresh() {
    let d = tmp("events");
    let (_w, n) = start(&d, Mode::EventsAndPolling);
    std::thread::sleep(Duration::from_millis(300));
    let before = n.load(Ordering::SeqCst);
    fs::create_dir_all(d.join("NB")).unwrap();
    fs::write(d.join("NB/new.xnote"), b"x").unwrap();
    assert!(wait_for(&n, before + 1, 5), "no refresh after a new note");
}

#[test]
fn polling_alone_sees_changes_on_mounts_without_events() {
    let d = tmp("poll");
    fs::write(d.join("a.xnote"), b"x").unwrap();
    let (_w, n) = start(&d, Mode::PollingOnly);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(n.load(Ordering::SeqCst), 0, "nothing changed, nothing to refresh");
    fs::write(d.join("b.xnote"), b"x").unwrap();
    assert!(wait_for(&n, 1, 5), "polling missed a new note");
}

#[test]
fn bursts_are_debounced() {
    let d = tmp("burst");
    let (_w, n) = start(&d, Mode::EventsAndPolling);
    std::thread::sleep(Duration::from_millis(300));
    let before = n.load(Ordering::SeqCst);
    for i in 0..30 {
        fs::write(d.join(format!("n{i}.xnote")), b"x").unwrap();
    }
    assert!(wait_for(&n, before + 1, 5));
    std::thread::sleep(Duration::from_millis(800));
    let after = n.load(Ordering::SeqCst) - before;
    assert!(after <= 3, "30 writes should give one or two refreshes, got {after}");
}

#[test]
fn the_default_is_to_look_every_second() {
    // So strokes another app saves show up live (polling covers mounts with no events).
    assert_eq!(onecoat_viewer::watch::DEFAULT_POLL, Duration::from_secs(1));
    let d = tmp("default");
    fs::write(d.join("a.xnote"), b"x").unwrap();
    let n = Arc::new(AtomicUsize::new(0));
    let m = n.clone();
    let _w = Watch::start(&d, Mode::PollingOnly, onecoat_viewer::watch::DEFAULT_POLL, move || {
        m.fetch_add(1, Ordering::SeqCst);
    });
    std::thread::sleep(Duration::from_millis(300));
    fs::write(d.join("a.xnote"), b"a stroke was added").unwrap();
    let t = Instant::now();
    assert!(wait_for(&n, 1, 3));
    assert!(t.elapsed() < Duration::from_millis(1500), "seen after {:?}", t.elapsed());
}
