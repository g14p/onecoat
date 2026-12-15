// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a note's bytes live. [FileStore] is a file in the library; [MemoryStore] is for tests (and
//! anything that wants to hand the session bytes from elsewhere).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Tells versions of the bytes apart without reading them (a file's modified time and length).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub modified_ns: u128,
    pub len: u64,
}

pub trait Store: Send {
    /// None when it cannot tell: the bytes are read and compared instead.
    fn stamp(&self) -> Option<Stamp>;
    fn read(&self) -> io::Result<Vec<u8>>;
    /// Replace the bytes, all at once: a reader sees the old note or the new one, never half.
    fn write(&mut self, bytes: &[u8]) -> io::Result<()>;
    /// The file, for stores that are one.
    fn path(&self) -> Option<&Path> {
        None
    }
    /// A new store next to this one for a copy of the note, named after [label]
    /// ("Name (label).xnote", then "Name (label 2).xnote", …).
    fn sibling(&self, _label: &str) -> Option<Box<dyn Store>> {
        None
    }
    /// Something that writes bytes aside on any thread (the slow part of a save, INTENTIONS 176),
    /// for [Store::commit] to put in place. By default it just keeps them.
    fn stager(&self) -> Stager {
        Box::new(|bytes| Ok(Staged { bytes: Some(bytes), file: None }))
    }
    /// Put bytes written aside in place: like [Store::write], all at once.
    fn commit(&mut self, mut staged: Staged) -> io::Result<()> {
        match staged.bytes.take() {
            Some(b) => self.write(&b),
            None => Err(io::Error::other("nothing was written aside")),
        }
    }
}

/// Bytes a [Stager] wrote aside. Dropped without [Store::commit], they go away.
pub struct Staged {
    bytes: Option<Vec<u8>>,
    file: Option<PathBuf>,
}

impl Drop for Staged {
    fn drop(&mut self) {
        if let Some(f) = self.file.take() {
            let _ = std::fs::remove_file(f);
        }
    }
}

pub type Stager = Box<dyn FnOnce(Vec<u8>) -> io::Result<Staged> + Send>;

/// A file name next to [path] that is not taken: "Name (label).xnote", then "(label 2)", ….
pub fn free_sibling(path: &Path, label: &str) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("xnote").to_string();
    (1..)
        .map(|n| {
            let tag = if n == 1 { label.to_string() } else { format!("{label} {n}") };
            path.with_file_name(format!("{stem} ({tag}).{ext}"))
        })
        .find(|p| !p.exists())
        .expect("some name is free")
}

pub struct FileStore {
    path: PathBuf,
}

impl FileStore {
    pub fn new(path: impl Into<PathBuf>) -> FileStore {
        FileStore { path: path.into() }
    }

    /// The hidden file a save is written to before it replaces the note: in the same folder, so
    /// the replacing is a rename; hidden, so the library and sync clients' scans skip it.
    pub fn temp_path(&self) -> PathBuf {
        let name = self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.path.with_file_name(format!(".{name}.~onecoat"))
    }

    /// Where a save in the background writes the note aside ([Store::stager]).
    fn staged_path(&self) -> PathBuf {
        let name = self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.path.with_file_name(format!(".{name}.~onecoat-save"))
    }
}

impl Store for FileStore {
    fn stamp(&self) -> Option<Stamp> {
        let m = std::fs::metadata(&self.path).ok()?;
        let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
        Some(Stamp { modified_ns: t.as_nanos(), len: m.len() })
    }

    fn read(&self) -> io::Result<Vec<u8>> {
        std::fs::read(&self.path)
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        use std::io::Write;
        let tmp = self.temp_path();
        let result = (|| {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(bytes)?;
            f.sync_all()?;
            std::fs::rename(&tmp, &self.path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        result
    }

    fn path(&self) -> Option<&Path> {
        Some(&self.path)
    }

    fn sibling(&self, label: &str) -> Option<Box<dyn Store>> {
        Some(Box::new(FileStore::new(free_sibling(&self.path, label))))
    }

    fn stager(&self) -> Stager {
        let tmp = self.staged_path();
        Box::new(move |bytes| {
            use std::io::Write;
            // From here on a failure leaves no file behind.
            let staged = Staged { bytes: None, file: Some(tmp.clone()) };
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
            Ok(staged)
        })
    }

    fn commit(&mut self, mut staged: Staged) -> io::Result<()> {
        match staged.file.take() {
            Some(f) => std::fs::rename(&f, &self.path).inspect_err(|_| {
                let _ = std::fs::remove_file(&f);
            }),
            None => match staged.bytes.take() {
                Some(b) => self.write(&b),
                None => Err(io::Error::other("nothing was written aside")),
            },
        }
    }
}

/// Bytes in memory, shared between its clones: a test changes them "on disk" through one clone
/// while a session holds another. Copies made next to it ([Store::sibling]) are kept, for tests to
/// look at.
#[derive(Clone, Default)]
pub struct MemoryStore {
    /// The bytes (None: deleted), and a counter standing in for the modified time.
    inner: Arc<Mutex<(Option<Vec<u8>>, u64)>>,
    siblings: Arc<Mutex<Vec<(String, MemoryStore)>>>,
}

impl MemoryStore {
    pub fn new(bytes: Vec<u8>) -> MemoryStore {
        MemoryStore { inner: Arc::new(Mutex::new((Some(bytes), 1))), siblings: Default::default() }
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.inner.lock().unwrap().0.clone().unwrap_or_default()
    }

    /// Change the bytes, as another program would.
    pub fn set(&self, bytes: Vec<u8>) {
        let mut g = self.inner.lock().unwrap();
        g.0 = Some(bytes);
        g.1 += 1;
    }

    /// Delete it, as another program would.
    pub fn delete(&self) {
        let mut g = self.inner.lock().unwrap();
        g.0 = None;
        g.1 += 1;
    }

    pub fn exists(&self) -> bool {
        self.inner.lock().unwrap().0.is_some()
    }

    /// The copies made next to it, with their labels.
    pub fn siblings(&self) -> Vec<(String, MemoryStore)> {
        self.siblings.lock().unwrap().clone()
    }
}

impl Store for MemoryStore {
    fn stamp(&self) -> Option<Stamp> {
        let g = self.inner.lock().unwrap();
        g.0.as_ref().map(|b| Stamp { modified_ns: g.1 as u128, len: b.len() as u64 })
    }

    fn read(&self) -> io::Result<Vec<u8>> {
        self.inner.lock().unwrap().0.clone().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.set(bytes.to_vec());
        Ok(())
    }

    fn sibling(&self, label: &str) -> Option<Box<dyn Store>> {
        let s = MemoryStore::new(Vec::new());
        s.delete();
        self.siblings.lock().unwrap().push((label.to_string(), s.clone()));
        Some(Box::new(s))
    }
}
