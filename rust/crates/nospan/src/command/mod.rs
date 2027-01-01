//! A span for a child process the tool runs, such as the command
//! `nospan exec` wraps.

mod attributes;
mod start;

pub(crate) use attributes::base_name;
pub use start::start_command;

use std::process::Command;

use opentelemetry::{Context, KeyValue, trace::TraceContextExt};

use crate::{propagate::propagate_from, state::Outcome};

/// A CLIENT span for one child process, a child of the invocation span.
/// Inert when telemetry is off. Call [`CommandSpan::end`] when the child
/// exits; dropping it without `end` marks it `unfinished`.
pub struct CommandSpan {
    cx: Option<Context>,
}

impl CommandSpan {
    /// Makes `cmd` a child of this span (`TRACEPARENT`, `TRACESTATE`,
    /// `BAGGAGE`), replacing inherited values. Nothing when inert.
    pub fn propagate(&self, cmd: &mut Command) {
        if let Some(cx) = &self.cx {
            propagate_from(cx, cmd);
        }
    }

    /// Records the child's `process.pid`.
    pub fn set_pid(&self, pid: u32) {
        if let Some(cx) = &self.cx {
            cx.span()
                .set_attribute(KeyValue::new("process.pid", i64::from(pid)));
        }
    }

    /// Ends the span with the child's exit code. A non-zero code also sets
    /// `error.type` (`error_type`, else `exit_<code>`) and an error status.
    /// For a child killed by a signal, pass the code your tool exits with
    /// and `Some("signal_<n>")`.
    pub fn end(mut self, code: i32, error_type: Option<&str>) {
        self.close(Outcome::Exit(code), error_type);
    }

    fn close(&mut self, outcome: Outcome, error_type: Option<&str>) {
        if let Some(cx) = self.cx.take() {
            let span = cx.span();
            outcome.mark(&span, error_type.map(str::to_owned), None);
            span.end();
        }
    }
}

impl Drop for CommandSpan {
    fn drop(&mut self) {
        self.close(Outcome::Unfinished, None);
    }
}
