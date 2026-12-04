// SPDX-License-Identifier: GPL-3.0-or-later
//! The rendered PDF pages kept ready, for every note at once, so a note opened again (or one whose
//! first pages were preloaded) shows its PDF at once instead of waiting for the renderer.
//!
//! Pages are found by the note's key (see `pdfwork::note_key`) and the note page. They are kept
//! within a memory budget: when a page seen on screen needs room, the pages seen longest ago go,
//! but never one drawn in this frame or the one before. A preloaded page is only a guess, so it
//! only takes room that is free.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// What the pool holds, as `(key, note page, pixel width)`: shared with the render threads, which
/// skip a preload already held.
pub type Held = Arc<Mutex<HashSet<(u64, usize, usize)>>>;

struct Entry<T> {
    width: usize,
    bytes: usize,
    seen: u64,
    value: T,
}

pub struct Pool<T> {
    entries: HashMap<(u64, usize), Entry<T>>,
    budget: usize,
    used: usize,
    frame: u64,
    held: Held,
}

impl<T> Pool<T> {
    /// A pool that keeps about [budget] bytes of pages.
    pub fn new(budget: usize) -> Pool<T> {
        Pool { entries: HashMap::new(), budget, used: 0, frame: 2, held: Held::default() }
    }

    pub fn set_budget(&mut self, budget: usize) {
        self.budget = budget;
        self.trim();
    }

    pub fn held(&self) -> Held {
        self.held.clone()
    }

    /// A new frame begins: pages not drawn in it or the last one may go when room is needed.
    pub fn frame(&mut self) {
        self.frame += 1;
    }

    /// The page and the width it was rendered at; it counts as seen now.
    pub fn get(&mut self, key: u64, page: usize) -> Option<(usize, &T)> {
        let frame = self.frame;
        self.entries.get_mut(&(key, page)).map(|e| {
            e.seen = frame;
            (e.width, &e.value)
        })
    }

    /// The width the page is held at, without counting it as seen.
    pub fn width(&self, key: u64, page: usize) -> Option<usize> {
        self.entries.get(&(key, page)).map(|e| e.width)
    }

    /// Keep a page rendered for the screen ([bytes] of memory), replacing an older render of it;
    /// pages seen longest ago make room.
    pub fn put(&mut self, key: u64, page: usize, width: usize, bytes: usize, value: T) {
        self.remove(key, page);
        self.insert(key, page, width, bytes, value, self.frame);
        self.trim();
    }

    /// Keep a preloaded page, if it fits in the room that is free and the page is not held yet.
    pub fn offer(&mut self, key: u64, page: usize, width: usize, bytes: usize, value: T) -> bool {
        if !self.takes(key, page, bytes) {
            return false;
        }
        // Counts as seen just before anything on screen now, so pages looked at outlast it.
        self.insert(key, page, width, bytes, value, self.frame.saturating_sub(2));
        true
    }

    /// Whether [offer] would keep a preloaded page of [bytes] (asked before making it a texture).
    pub fn takes(&self, key: u64, page: usize, bytes: usize) -> bool {
        !self.entries.contains_key(&(key, page)) && self.used + bytes <= self.budget
    }

    /// Forget every page of [key].
    pub fn forget(&mut self, key: u64) {
        let pages: Vec<usize> = self.entries.keys().filter(|k| k.0 == key).map(|k| k.1).collect();
        for p in pages {
            self.remove(key, p);
        }
    }

    pub fn used(&self) -> usize {
        self.used
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn insert(&mut self, key: u64, page: usize, width: usize, bytes: usize, value: T, seen: u64) {
        self.used += bytes;
        self.held.lock().unwrap().insert((key, page, width));
        self.entries.insert((key, page), Entry { width, bytes, seen, value });
    }

    fn remove(&mut self, key: u64, page: usize) {
        if let Some(e) = self.entries.remove(&(key, page)) {
            self.used -= e.bytes;
            self.held.lock().unwrap().remove(&(key, page, e.width));
        }
    }

    /// Drop the pages seen longest ago until the pool fits, sparing those on screen.
    fn trim(&mut self) {
        while self.used > self.budget {
            let oldest = self.entries.iter().filter(|(_, e)| e.seen + 1 < self.frame).min_by_key(|(_, e)| e.seen).map(|(k, _)| *k);
            match oldest {
                Some((key, page)) => self.remove(key, page),
                None => break,
            }
        }
    }
}
