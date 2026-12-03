// SPDX-License-Identifier: GPL-3.0-or-later
//! Auto-refresh. File-system events (inotify) say "something changed" quickly; polling catches the
//! cloud mounts that send none (rclone, sshfs, some FUSE drives). Either way the decision is the
//! same: the folder's [fingerprint] changed since the last refresh. That debounces a sync client
//! writing thirty files into one refresh, and ignores events that change nothing (reads, temp files).

use crate::library::fingerprint;
use notify::{RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    EventsAndPolling,
    PollingOnly,
}

/// How often to look for changes when no event says so: every second, so strokes another app
/// saves show up live even on mounts that send no events.
pub const DEFAULT_POLL: Duration = Duration::from_secs(1);

/// How long the folder must be quiet after an event before it is looked at.
const SETTLE: Duration = Duration::from_millis(150);

enum Msg {
    Event,
    Stop,
}

/// Watching runs until this is dropped.
pub struct Watch {
    stop: Sender<Msg>,
    _events: Option<notify::RecommendedWatcher>,
    /// False when file-system events could not be set up and only polling runs.
    pub events: bool,
}

impl Watch {
    /// Watch [root]; call [on_change] (from a background thread) whenever a note or colour file
    /// under it is added, removed or rewritten. [poll] is how often to look without an event.
    pub fn start(root: &Path, mode: Mode, poll: Duration, on_change: impl Fn() + Send + 'static) -> Watch {
        let (tx, rx) = channel::<Msg>();
        let mut events = None;
        if mode == Mode::EventsAndPolling {
            let etx = tx.clone();
            let w = notify::recommended_watcher(move |r: notify::Result<notify::Event>| {
                if let Ok(e) = r {
                    if !matches!(e.kind, notify::EventKind::Access(_)) {
                        let _ = etx.send(Msg::Event);
                    }
                }
            });
            if let Ok(mut w) = w {
                if w.watch(root, RecursiveMode::Recursive).is_ok() {
                    events = Some(w);
                }
            }
        }
        let has_events = events.is_some();
        let root: PathBuf = root.to_path_buf();
        std::thread::Builder::new()
            .name("xnote-watch".into())
            .spawn(move || {
                let mut last = fingerprint(&root);
                loop {
                    match rx.recv_timeout(poll) {
                        Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                        Ok(Msg::Event) => {
                            // Let a burst of writes finish before looking.
                            loop {
                                match rx.recv_timeout(SETTLE) {
                                    Ok(Msg::Event) => continue,
                                    Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                                    Err(RecvTimeoutError::Timeout) => break,
                                }
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    let now = fingerprint(&root);
                    if now != last {
                        last = now;
                        on_change();
                    }
                }
            })
            .expect("cannot start the watch thread");
        Watch { stop: tx, _events: events, events: has_events }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.stop.send(Msg::Stop);
    }
}
