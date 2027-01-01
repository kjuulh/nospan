//! The status description from `Telemetry::fail`, cleaned at the end, once
//! the command path and recorded flag values are known.

use super::{State, lock};
use crate::scrub::status_message;

/// What a failure message may echo without being redacted.
#[derive(Default)]
pub(crate) struct Known {
    /// The recorded command path. Not at `Capture::Off`, which doesn't
    /// record it, so its words are redacted from the message too.
    pub path: Vec<String>,
    /// Allowlisted flag values that are being recorded.
    pub allowed: Vec<String>,
}

impl State {
    /// The failure message without this process's argument values or home
    /// directory, scrubbed.
    pub(super) fn failure_description(&self) -> Option<String> {
        let message = lock(&self.failure).take()?;
        let args: Vec<String> = std::env::args_os()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let home = std::env::var_os("HOME");
        let home = home.as_ref().and_then(|h| h.to_str());
        let known = lock(&self.known);
        Some(status_message(
            &args,
            &known.path,
            &known.allowed,
            home,
            &message,
        ))
    }
}
