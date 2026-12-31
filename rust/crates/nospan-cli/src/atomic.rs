//! Writes a file as `<path>.tmp` and renames it into place, so readers never
//! see a partial file. The file is created exclusively with mode 0600.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};

/// Calls `write` with a buffered writer on `<path>.tmp`, then syncs and
/// renames it to `path`. On any error the `.tmp` is removed. An existing
/// `.tmp` (or a symlink in its place) fails the write.
pub fn write_atomic<T>(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<T>,
) -> io::Result<T> {
    let tmp = tmp_path(path);
    let file = create_private(&tmp)?;
    let result = finish(file, write).and_then(|value| {
        fs::rename(&tmp, path)?;
        Ok(value)
    });
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn finish<T>(
    file: File,
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<T>,
) -> io::Result<T> {
    let mut out = BufWriter::new(file);
    let value = write(&mut out)?;
    out.flush()?;
    out.get_ref().sync_all()?;
    Ok(value)
}

/// `<path>.tmp`, next to `path`.
pub fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    PathBuf::from(name)
}

fn create_private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
