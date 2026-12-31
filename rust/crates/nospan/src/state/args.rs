//! The argv for [`Capture::Redacted`]: which short flags hide values, and
//! the redacted `process.command_args`.

use std::ffi::OsString;

use opentelemetry::trace::TraceContextExt;

use super::{State, lock};
use crate::{Capture, process};

impl State {
    /// The process argv, redacted, only at [`Capture::Redacted`]. Set at
    /// the end, once the CLI framework has named its short flags.
    pub(super) fn record_command_args(&self) {
        if self.capture == Capture::Redacted {
            let args: Vec<OsString> = std::env::args_os().collect();
            let attribute = process::command_args(&args, &lock(&self.args));
            self.cx.span().set_attribute(attribute);
        }
    }
}
