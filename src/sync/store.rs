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
}

/// Bytes in memory, shared between its clones: a test changes them "on disk" through one clone
/// while a session holds another.
#[derive(Clone, Default)]
pub struct MemoryStore(Arc<Mutex<(Vec<u8>, u64)>>);

impl MemoryStore {
    pub fn new(bytes: Vec<u8>) -> MemoryStore {
        MemoryStore(Arc::new(Mutex::new((bytes, 1))))
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.0.lock().unwrap().0.clone()
    }

    /// Change the bytes, as another program would.
    pub fn set(&self, bytes: Vec<u8>) {
        let mut g = self.0.lock().unwrap();
        g.0 = bytes;
        g.1 += 1;
    }
}

impl Store for MemoryStore {
    fn stamp(&self) -> Option<Stamp> {
        let g = self.0.lock().unwrap();
        Some(Stamp { modified_ns: g.1 as u128, len: g.0.len() as u64 })
    }

    fn read(&self) -> io::Result<Vec<u8>> {
        Ok(self.bytes())
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.set(bytes.to_vec());
        Ok(())
    }
}
