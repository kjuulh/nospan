//! Whether `exec` would find and be allowed to run a command's program,
//! checked before the invocation span ends so a failed handover is reported
//! as the tool's failure rather than exported as a finished exec. Mirrors
//! execvp: a program with a `/` is used as is (from the command's working
//! directory), any other is searched for on the command's `PATH`.

use std::{
    ffi::{CString, OsStr},
    io,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
};

/// `Ok` when `cmd`'s program resolves to an executable file; otherwise the
/// error `exec` would most likely return (`NotFound` or `PermissionDenied`).
pub(crate) fn check(cmd: &Command) -> io::Result<()> {
    let program = Path::new(cmd.get_program());
    if program.as_os_str().as_bytes().contains(&b'/') {
        return executable(&in_dir(cmd, program));
    }
    let mut denied = false;
    for dir in std::env::split_paths(&search_path(cmd)) {
        match executable(&in_dir(cmd, &dir.join(program))) {
            Ok(()) => return Ok(()),
            Err(e) => denied |= e.kind() == io::ErrorKind::PermissionDenied,
        }
    }
    Err(if denied {
        io::ErrorKind::PermissionDenied.into()
    } else {
        io::ErrorKind::NotFound.into()
    })
}

/// The `PATH` the command will search: its own override, else the process's.
fn search_path(cmd: &Command) -> std::ffi::OsString {
    let own = cmd.get_envs().find(|(key, _)| *key == OsStr::new("PATH"));
    match own {
        Some((_, value)) => value.map(OsStr::to_owned).unwrap_or_default(),
        None => std::env::var_os("PATH").unwrap_or_default(),
    }
}

/// A relative path as seen from the command's working directory, if set.
fn in_dir(cmd: &Command, path: &Path) -> PathBuf {
    match cmd.get_current_dir() {
        Some(dir) if path.is_relative() => dir.join(path),
        _ => path.to_owned(),
    }
}

fn executable(path: &Path) -> io::Result<()> {
    if !std::fs::metadata(path)?.is_file() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let c = CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: `c` is a valid NUL-terminated string for the call's duration.
    if unsafe { libc::access(c.as_ptr(), libc::X_OK) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests;
