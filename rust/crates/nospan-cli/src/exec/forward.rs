//! Signals while the wrapped command runs.
//!
//! - `SIGINT` is left to process-group semantics. A terminal's Ctrl-C
//!   already reaches the child, which shares nospan's foreground process
//!   group, so it is not sent again (a second `SIGINT` means "force quit" to
//!   tools such as terraform). nospan itself survives it, waits for the
//!   child and flushes.
//! - `SIGTERM` is forwarded to the child. Supervisors (`docker stop`, CI
//!   cancellation, `kill`) usually send it to one pid only.
//!
//! Handlers, unlike ignored signals, reset to the default in the child at
//! `exec`, so the child sees ordinary signal dispositions. `libc` is used
//! because std has no signal API; it is already in the lockfile.

#[cfg(unix)]
mod imp {
    use std::sync::atomic::{AtomicI32, Ordering};

    /// The child's pid once spawned; 0 before.
    static CHILD: AtomicI32 = AtomicI32::new(0);

    extern "C" fn on_signal(signal: libc::c_int) {
        let pid = CHILD.load(Ordering::SeqCst);
        if signal == libc::SIGTERM && pid > 0 {
            // SAFETY: kill is async-signal-safe and takes plain integers.
            unsafe { libc::kill(pid, signal) };
        }
    }

    pub fn install() {
        for signal in [libc::SIGINT, libc::SIGTERM] {
            // SAFETY: a zeroed sigaction is valid; the handler only reads
            // an atomic and calls kill, both async-signal-safe.
            unsafe {
                let mut action: libc::sigaction = std::mem::zeroed();
                action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
                action.sa_flags = libc::SA_RESTART;
                libc::sigemptyset(&mut action.sa_mask);
                libc::sigaction(signal, &action, std::ptr::null_mut());
            }
        }
    }

    pub fn watch(pid: u32) {
        CHILD.store(i32::try_from(pid).unwrap_or(0), Ordering::SeqCst);
    }
}

#[cfg(not(unix))]
mod imp {
    pub fn install() {}
    pub fn watch(_: u32) {}
}

/// Installs the handlers; call before spawning.
pub fn install() {
    imp::install();
}

/// Sets the pid `SIGTERM` is forwarded to.
pub fn watch(pid: u32) {
    imp::watch(pid);
}
