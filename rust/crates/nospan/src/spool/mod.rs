//! The spool writer: one OTLP request body per file, written atomically
//! under fixed caps. The format is specified in `spec/spool.md`.

mod fs;
mod name;
mod usage;

use std::{
    io,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::signal::Signal;

#[cfg(test)]
pub(crate) use name::unique as unique_name;

/// Most bytes a spool may hold, counted over every file in it.
pub(crate) const MAX_BYTES: u64 = 64 * 1024 * 1024;
/// Most files a spool may hold.
pub(crate) const MAX_FILES: u64 = 10_000;

/// A spool directory shared by every signal of this process.
#[derive(Debug)]
pub(crate) struct Spool {
    root: PathBuf,
    max_bytes: u64,
    max_files: u64,
    dropped: AtomicU64,
}

impl Spool {
    pub fn new(root: PathBuf) -> Self {
        Self::with_caps(root, MAX_BYTES, MAX_FILES)
    }

    pub fn with_caps(root: PathBuf, max_bytes: u64, max_files: u64) -> Self {
        Self {
            root,
            max_bytes,
            max_files,
            dropped: AtomicU64::new(0),
        }
    }

    /// Writes `body` as one file for `signal`. A full spool or a write error
    /// drops the batch and counts it.
    pub fn write(&self, signal: Signal, body: &[u8]) -> io::Result<()> {
        let result = self.try_write(signal, body);
        if result.is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
        result
    }

    /// Batches dropped by this process because the spool was full or a
    /// write failed.
    #[cfg(test)]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    fn try_write(&self, signal: Signal, body: &[u8]) -> io::Result<()> {
        let used = usage::measure(&self.root);
        let len = body.len() as u64;
        if used.files + 1 > self.max_files || used.bytes + len > self.max_bytes {
            return Err(io::Error::new(io::ErrorKind::StorageFull, "spool is full"));
        }
        let dir = self.root.join(signal.name());
        fs::create_private_dir(&dir)?;
        fs::write_atomic(&dir, &name::unique(), body)
    }
}

#[cfg(test)]
mod tests;
