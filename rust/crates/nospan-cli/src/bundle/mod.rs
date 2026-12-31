//! `nospan bundle`: packs a spool into one portable file (`spec/spool.md`).
//!
//! The operator chose a plain record file without compression: no archive
//! or codec dependency, and `nospan ship` replays it directly.

mod error;
pub mod format;
mod reader;

pub use error::FormatError;
pub use reader::Reader;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::{
    atomic,
    spool::{self, SpoolFile},
};

/// What one `bundle` run did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    /// Records written.
    pub records: usize,
    /// Source files deleted (only with `remove`).
    pub removed: usize,
}

/// Writes every finished spool file in `dir` to `output`, oldest first per
/// signal. The bundle is written as `<output>.tmp` (mode 0600) and renamed.
/// With `remove`, the source files are deleted only after the rename.
pub fn bundle(dir: &Path, output: &Path, remove: bool) -> io::Result<Summary> {
    let files = spool::list(dir)?;
    atomic::write_atomic(output, |out| write_files(out, &files))?;
    let mut summary = Summary {
        records: files.len(),
        removed: 0,
    };
    if remove {
        for file in &files {
            fs::remove_file(&file.path)?;
            summary.removed += 1;
        }
    }
    Ok(summary)
}

fn write_files(out: &mut impl io::Write, files: &[SpoolFile]) -> io::Result<()> {
    format::write_magic(out)?;
    for file in files {
        let body = fs::read(&file.path)?;
        format::write_record(out, file.signal, &body).map_err(|e| with_path(e, &file.path))?;
    }
    Ok(())
}

fn with_path(error: io::Error, path: &Path) -> io::Error {
    let path = PathBuf::from(path.file_name().unwrap_or_default());
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}
