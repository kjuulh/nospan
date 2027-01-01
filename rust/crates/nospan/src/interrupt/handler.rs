//! The async-signal-safe part. The handler only writes the signal number to
//! a pipe; a nospan thread reads it and does the flush, which may allocate,
//! lock and block as a signal handler never may (the self-pipe pattern).

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::SeqCst};

use libc::c_int;

/// The pipe's write end, for the handler.
static PIPE: AtomicI32 = AtomicI32::new(-1);
/// Set by the first signal; a second one kills the process at once.
static FLUSHING: AtomicBool = AtomicBool::new(false);

/// Takes each of `signals` still at its default disposition and calls `on`
/// on a nospan thread when one arrives.
pub(super) fn install(signals: &[c_int], on: fn(i32) -> !) {
    let Some((read, write)) = pipe() else {
        return;
    };
    PIPE.store(write, SeqCst);
    let listener = std::thread::Builder::new()
        .name("nospan-signals".into())
        .spawn(move || listen(read, on));
    if listener.is_ok() {
        signals.iter().for_each(|&signal| take(signal));
    }
}

/// Restores `signal`'s default disposition and raises it on this thread.
pub(super) fn die_by(signal: i32) -> ! {
    // SAFETY: plain libc calls on a local signal set.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, signal);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        libc::raise(signal);
    }
    // Only reached for a signal whose default is not to terminate.
    std::process::exit(128 + signal)
}

fn listen(read: c_int, on: fn(i32) -> !) {
    let mut byte = 0u8;
    loop {
        // SAFETY: reads one byte into a live local.
        let n = unsafe { libc::read(read, (&raw mut byte).cast(), 1) };
        if n == 1 {
            on(i32::from(byte));
        }
        let interrupted = std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted;
        if n == 0 || !interrupted {
            return;
        }
    }
}

/// A close-on-exec pipe whose write end never blocks the handler.
fn pipe() -> Option<(c_int, c_int)> {
    let mut fds = [0 as c_int; 2];
    // SAFETY: `fds` has room for the two descriptors pipe writes.
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: fcntl on descriptors this function just opened.
    unsafe {
        for fd in fds {
            libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
        }
        let flags = libc::fcntl(fds[1], libc::F_GETFL);
        libc::fcntl(fds[1], libc::F_SETFL, flags | libc::O_NONBLOCK);
    }
    Some((fds[0], fds[1]))
}

/// Installs the handler for `signal` unless the tool handles or ignores it.
fn take(signal: c_int) {
    // SAFETY: zeroed sigaction structs are valid; the handler is
    // async-signal-safe.
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        let queried = libc::sigaction(signal, std::ptr::null(), &mut old) == 0;
        if !queried || old.sa_sigaction != libc::SIG_DFL {
            return;
        }
        let mut new: libc::sigaction = std::mem::zeroed();
        new.sa_sigaction = on_signal as extern "C" fn(c_int) as libc::sighandler_t;
        new.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&mut new.sa_mask);
        libc::sigaction(signal, &new, std::ptr::null_mut());
    }
}

extern "C" fn on_signal(signal: c_int) {
    if FLUSHING.swap(true, SeqCst) {
        // SAFETY: signal and raise are async-signal-safe; the raised signal
        // stays pending until this handler returns, then kills the process.
        unsafe {
            libc::signal(signal, libc::SIG_DFL);
            libc::raise(signal);
        }
        return;
    }
    let errno = errno::save();
    let byte = signal as u8;
    // SAFETY: write is async-signal-safe; the descriptor is non-blocking.
    unsafe { libc::write(PIPE.load(SeqCst), (&raw const byte).cast(), 1) };
    errno::restore(errno);
}

/// The handler must leave `errno` as the interrupted code had it.
mod errno {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    use libc::__errno_location as location;
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    use libc::__error as location;

    pub fn save() -> i32 {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
    }

    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd"
    ))]
    pub fn restore(value: i32) {
        // SAFETY: the thread's errno slot is always valid to write.
        unsafe { *location() = value };
    }

    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd"
    )))]
    pub fn restore(_: i32) {}
}
