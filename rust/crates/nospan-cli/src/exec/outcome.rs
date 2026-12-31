//! How a wrapped command ended, as an exit code and an `error.type`, with
//! the shell's conventions: 127 not found, 126 not runnable, 128+n for a
//! signal.

use std::{io, process::ExitStatus};

/// The exit code `nospan exec` returns, and the low-cardinality
/// `error.type` for the span when it is not 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub code: i32,
    pub error_type: Option<String>,
}

impl Ended {
    fn exit(code: i32) -> Self {
        let error_type = (code != 0).then(|| format!("exit_{code}"));
        Self { code, error_type }
    }

    fn failed(code: i32, error_type: &str) -> Self {
        Self {
            code,
            error_type: Some(error_type.to_owned()),
        }
    }
}

/// The outcome of a child that ran: its exit code, or 128+n and
/// `signal_<n>` when a signal killed it.
pub fn from_status(status: ExitStatus) -> Ended {
    if let Some(code) = status.code() {
        return Ended::exit(code);
    }
    match signal_of(status) {
        Some(signal) => Ended::failed(128 + signal, &format!("signal_{signal}")),
        None => Ended::failed(1, "unknown_exit"),
    }
}

/// The outcome of a child that could not be started.
pub fn from_spawn_error(error: &io::Error) -> Ended {
    match error.kind() {
        io::ErrorKind::NotFound => Ended::failed(127, "not_found"),
        io::ErrorKind::PermissionDenied => Ended::failed(126, "permission_denied"),
        _ => Ended::failed(126, "spawn_failed"),
    }
}

/// The outcome when waiting for the child failed.
pub fn wait_failed() -> Ended {
    Ended::failed(1, "wait_failed")
}

#[cfg(unix)]
fn signal_of(status: ExitStatus) -> Option<i32> {
    std::os::unix::process::ExitStatusExt::signal(&status)
}

#[cfg(not(unix))]
fn signal_of(_: ExitStatus) -> Option<i32> {
    None
}
