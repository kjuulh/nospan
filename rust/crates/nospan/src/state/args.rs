//! The argv for [`Capture::Redacted`]: which short flags hide values, and
//! the redacted `process.command_args`.

use std::ffi::OsString;

use opentelemetry::trace::TraceContextExt;

use super::{State, lock};
use crate::{Capture, names::is_sensitive_name, process};

impl State {
    /// Notes short flags whose long name is sensitive (`('p', "password")`),
    /// so `-p hunter2` is redacted like `--password hunter2`.
    pub fn short_flags(&self, aliases: &[(char, &str)]) {
        if self.capture < Capture::Redacted {
            return;
        }
        let sensitive = aliases.iter().filter(|(_, long)| is_sensitive_name(long));
        lock(&self.args)
            .shorts
            .extend(sensitive.map(|(short, _)| *short));
    }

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
