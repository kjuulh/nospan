//! Ending the invocation from anywhere in the tool, without the handle:
//! deep `exit` calls and handing the process over with `exec`.

use crate::{live, state::Outcome};

/// Ends the invocation span with `code` and flushes within the deadline,
/// without exiting. A later [`crate::Telemetry::finish`] does nothing more.
/// Nothing when telemetry is off.
pub fn end(code: i32) {
    if let Some(state) = live::state() {
        state.finish(Outcome::Exit(code));
    }
}

/// [`end`], then exits the process with `code`. For tools that call
/// `std::process::exit` deep in the call tree, which skips destructors.
pub fn exit(code: i32) -> ! {
    end(code);
    std::process::exit(code)
}

/// Hands the process over to `cmd`: makes it a child of the current span,
/// ends the invocation span (marked `nospan.cli.exec` with the program's
/// base name, no exit code) and flushes, then replaces the process image.
/// Returns only if the `exec` fails, with its error. When the program is
/// missing or not executable, that is found first and the span is left open,
/// so the tool reports the failure as usual (e.g. [`exit`] with its code).
#[cfg(unix)]
pub fn exec(cmd: &mut std::process::Command) -> std::io::Error {
    use std::os::unix::process::CommandExt;
    if let Err(error) = crate::runnable::check(cmd) {
        return error;
    }
    crate::propagate(cmd);
    if let Some(state) = live::state() {
        let program = crate::command::base_name(cmd.get_program());
        state.finish(Outcome::Exec(program));
    }
    cmd.exec()
}
