//! `nospan bundle`: packs a spool into one portable archive.
//!
//! The archive holds `<signal>/<name>.pb` entries, the same layout as the
//! spool, so unpacking it gives a directory `nospan ship` can replay.
//! Writing the tar needs the `tar` crate, which awaits operator approval.

pub mod format;

use std::{
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    compress,
    spool::{self, SpoolFile},
};

/// What a bundle run would write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub files: Vec<SpoolFile>,
    pub output: PathBuf,
}

/// Lists the files to bundle and picks the output path: `output` if given,
/// else `nospan-<unix_secs>.<ext>` in the current directory.
pub fn plan(dir: &Path, output: Option<&Path>) -> io::Result<Plan> {
    let files = spool::list(dir)?;
    let output = output.map_or_else(default_output, Path::to_path_buf);
    Ok(Plan { files, output })
}

fn default_output() -> PathBuf {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    PathBuf::from(format!("nospan-{secs}.{}", compress::EXTENSION))
}

/// Writes the bundle. Not implemented until `tar` and `zstd` are approved.
pub fn write(plan: &Plan) -> io::Result<()> {
    let _ = plan;
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "nospan bundle is not implemented yet",
    ))
}
