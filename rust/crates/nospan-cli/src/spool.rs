//! Reads a spool directory (`spec/spool.md`, design §3.3(b)):
//! `<spool>/<signal>/<unix_nanos>-<pid>-<rand>.pb`, written as `.tmp` and
//! renamed. Only finished `.pb` regular files are listed; `.tmp` files,
//! symlinks, other names and the `failed/` directory are skipped.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// An OTLP signal; each has its own spool subdirectory and `/v1/<signal>` path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Signal {
    Traces,
    Logs,
    Metrics,
}

impl Signal {
    /// All signals, in the order files are shipped.
    pub const ALL: [Signal; 3] = [Signal::Traces, Signal::Logs, Signal::Metrics];

    /// Directory name and OTLP path segment.
    pub fn as_str(self) -> &'static str {
        match self {
            Signal::Traces => "traces",
            Signal::Logs => "logs",
            Signal::Metrics => "metrics",
        }
    }

    /// The record tag in a bundle (`spec/spool.md`).
    pub fn code(self) -> u8 {
        self as u8 + 1
    }

    /// The signal for a bundle record tag.
    pub fn from_code(code: u8) -> Option<Signal> {
        Signal::ALL.get(usize::from(code).checked_sub(1)?).copied()
    }
}

/// Where files that the endpoint rejected permanently are moved.
pub const FAILED_DIR: &str = "failed";

/// One finished spool file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpoolFile {
    pub signal: Signal,
    pub path: PathBuf,
}

/// Lists finished files for every signal, oldest name first within a
/// signal. A missing signal directory is treated as empty.
pub fn list(spool: &Path) -> io::Result<Vec<SpoolFile>> {
    let mut files = Vec::new();
    for signal in Signal::ALL {
        files.extend(list_signal(spool, signal)?);
    }
    Ok(files)
}

/// Lists finished files for one signal, sorted by name. Names start with
/// the write time in nanoseconds, so this is oldest first.
pub fn list_signal(spool: &Path, signal: Signal) -> io::Result<Vec<SpoolFile>> {
    let mut paths = Vec::new();
    for entry in read_dir_or_empty(&spool.join(signal.as_str()))? {
        let entry = entry?;
        if is_finished(&entry)? {
            paths.push(entry.path());
        }
    }
    paths.sort();
    Ok(paths
        .into_iter()
        .map(|path| SpoolFile { signal, path })
        .collect())
}

/// Like `fs::read_dir`, but a missing directory yields no entries.
fn read_dir_or_empty(dir: &Path) -> io::Result<impl Iterator<Item = io::Result<fs::DirEntry>>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => Some(entries),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    Ok(entries.into_iter().flatten())
}

/// A regular file (not a symlink) named `*.pb`.
fn is_finished(entry: &fs::DirEntry) -> io::Result<bool> {
    let is_pb = Path::new(&entry.file_name())
        .extension()
        .is_some_and(|ext| ext == "pb");
    Ok(is_pb && entry.file_type()?.is_file())
}

/// Moves a rejected file to `<spool>/failed/<signal>/<name>`, keeping the
/// signal so the file can be inspected or replayed later.
pub fn move_to_failed(spool: &Path, file: &SpoolFile) -> io::Result<PathBuf> {
    let dir = spool.join(FAILED_DIR).join(file.signal.as_str());
    fs::create_dir_all(&dir)?;
    let name = file
        .path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "spool file has no name"))?;
    let target = dir.join(name);
    fs::rename(&file.path, &target)?;
    Ok(target)
}
