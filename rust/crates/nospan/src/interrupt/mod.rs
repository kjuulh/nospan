//! Opt-in flush when the process is interrupted. A library must not take
//! signals by default, so nothing here runs unless the tool asks for it, and
//! each path ends the way the signal would have: default disposition,
//! re-raised, so the exit status and the shell's view stay the same.

mod handler;

use std::sync::Once;

use crate::{live, state::Outcome};

/// The signals [`flush_on_signals`] takes: Ctrl-C, `kill` and a closed
/// terminal.
const SIGNALS: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];

static INSTALL: Once = Once::new();

/// Ends the invocation span and flushes when SIGINT, SIGTERM or SIGHUP
/// arrives, then dies by that signal as the process would have without
/// nospan. Signals the tool already handles or ignores are left alone, so
/// call this after installing the tool's own handlers. A second signal
/// during the flush kills the process at once.
///
/// Nothing when telemetry is off. Tools with their own handler call
/// [`exit_by_signal`] from it instead.
pub fn flush_on_signals() {
    if live::state().is_some() {
        INSTALL.call_once(|| handler::install(&SIGNALS, exit_by_signal));
    }
}

/// Ends the invocation span as killed by `signal` and flushes within the
/// deadline, then restores the signal's default disposition and raises it,
/// so the process dies by it. For a tool's own signal handling, such as
/// after `tokio::signal::ctrl_c().await`. Call it from an ordinary thread,
/// never from inside a signal handler.
pub fn exit_by_signal(signal: i32) -> ! {
    if let Some(state) = live::state() {
        state.finish(Outcome::Signal(signal));
    }
    handler::die_by(signal)
}
