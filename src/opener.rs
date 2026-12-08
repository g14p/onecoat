// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening notes on a thread (INTENTIONS 82): reading, unpacking and remembering a version of a
//! big note takes a second or two, which the window must not wait for. A click asks for its note
//! here and waits only briefly; a note pointed at (the mouse resting on it or its folder) is
//! asked for before the click.

use crate::sync::{FileStore, History, Mode, Session};
use std::any::Any;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A note opened on a thread.
pub struct Opened {
    pub path: PathBuf,
    pub session: Result<Session, String>,
    /// What [Opener::prepare_with] made of it on the thread too.
    pub prepared: Option<Box<dyn Any + Send>>,
}

type Prepare = Arc<dyn Fn(&Session) -> Box<dyn Any + Send> + Send + Sync>;

type HistoryOf = Arc<dyn Fn(&Path) -> History + Send + Sync>;

pub struct Opener {
    tx: Sender<Opened>,
    rx: Receiver<Opened>,
    busy: HashSet<PathBuf>,
    /// Finished while waiting for another note.
    ready: Vec<Opened>,
    history: HistoryOf,
    /// Called on the thread when a note is opened (the window draws again).
    wake: Arc<dyn Fn() + Send + Sync>,
    prepare: Option<Prepare>,
}

impl Default for Opener {
    fn default() -> Opener {
        Opener::with_history(History::for_note)
    }
}

impl Opener {
    /// With the history each note is kept in (tests give their own).
    pub fn with_history(history: impl Fn(&Path) -> History + Send + Sync + 'static) -> Opener {
        let (tx, rx) = channel();
        Opener { tx, rx, busy: HashSet::new(), ready: vec![], history: Arc::new(history), wake: Arc::new(|| {}), prepare: None }
    }

    /// Call [wake] whenever a note is opened.
    pub fn on_done(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        self.wake = Arc::new(wake);
    }

    /// Also run [f] on the thread for each note opened (what showing it needs, made ahead).
    pub fn prepare_with(&mut self, f: impl Fn(&Session) -> Box<dyn Any + Send> + Send + Sync + 'static) {
        self.prepare = Some(Arc::new(f));
    }

    /// Start opening the note at [path]. False when it is being opened already.
    pub fn ask(&mut self, path: &Path, mode: Mode) -> bool {
        if !self.busy.insert(path.to_path_buf()) {
            return false;
        }
        let (tx, history, wake, prepare, path) = (self.tx.clone(), self.history.clone(), self.wake.clone(), self.prepare.clone(), path.to_path_buf());
        let spawned = std::thread::Builder::new().name("onecoat-open".into()).spawn(move || {
            let session = Session::open_with(Box::new(FileStore::new(&path)), history(&path), mode);
            let prepared = match (&session, &prepare) {
                (Ok(s), Some(f)) => Some(f(s)),
                _ => None,
            };
            let _ = tx.send(Opened { path, session, prepared });
            wake();
        });
        if spawned.is_err() {
            self.busy.clear();
        }
        spawned.is_ok()
    }

    /// Whether the note at [path] is being opened.
    pub fn busy_with(&self, path: &Path) -> bool {
        self.busy.contains(path)
    }

    fn arrived(&mut self, o: Opened) {
        self.busy.remove(&o.path);
        self.ready.push(o);
    }

    /// The notes opened since the last call.
    pub fn finished(&mut self) -> Vec<Opened> {
        while let Ok(o) = self.rx.try_recv() {
            self.arrived(o);
        }
        std::mem::take(&mut self.ready)
    }

    /// Wait up to [limit] for the note at [path]; others finished meanwhile stay for [finished].
    pub fn wait_for(&mut self, path: &Path, limit: Duration) -> Option<Opened> {
        let end = Instant::now() + limit;
        loop {
            if let Some(i) = self.ready.iter().position(|o| o.path == path) {
                return Some(self.ready.remove(i));
            }
            if !self.busy.contains(path) {
                return None;
            }
            match self.rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(o) => self.arrived(o),
                Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }
}
