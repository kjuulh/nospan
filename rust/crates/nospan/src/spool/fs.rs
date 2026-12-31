//! Private directories and atomic, create-exclusive file writes.

use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write},
    path::Path,
};

/// Creates `dir` and missing parents with mode 0700. Existing directories
/// keep their mode: the spool may be a mount owned by someone else.
pub(crate) fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

/// Writes `<dir>/<name>.tmp` (create-exclusive, mode 0600), then renames it
/// to `<name>.pb`. Readers never see a partial `.pb`. A `.tmp` this call
/// created is removed if writing or renaming fails.
pub(crate) fn write_atomic(dir: &Path, name: &str, body: &[u8]) -> io::Result<()> {
    let tmp = dir.join(format!("{name}.tmp"));
    let mut file = create_new(&tmp)?;
    let result = file
        .write_all(body)
        .and_then(|()| fs::rename(&tmp, dir.join(format!("{name}.pb"))));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn create_new(path: &Path) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
