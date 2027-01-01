//! Starting a command span from the invocation.

use std::ffi::{OsStr, OsString};

use opentelemetry::{
    Context,
    trace::{SpanKind, TraceContextExt, Tracer},
};

use super::{
    attributes::{attributes, base_name},
    span::CommandSpan,
};
use crate::{Capture, Telemetry, live, root, state::State};

/// Like [`Telemetry::start_command`], for code that holds no handle.
pub fn start_command(program: &OsStr, args: &[OsString], ceiling: Capture) -> CommandSpan {
    match live::state() {
        Some(state) => start(&state, live::current_context(), program, args, ceiling),
        None => CommandSpan { cx: None },
    }
}

impl Telemetry {
    /// Starts a span for running `program` with `args` (without `program`).
    /// The span name and `process.executable.name` are `program`'s base name.
    /// `ceiling` caps what is recorded, and `NOSPAN_CAPTURE` can lower it:
    /// `process.args_count` from [`Capture::Names`], the redacted
    /// `process.command_args` only at [`Capture::Redacted`]. The span is a
    /// child of the current span: the current `tracing` span's, else the
    /// invocation span.
    pub fn start_command(
        &self,
        program: &OsStr,
        args: &[OsString],
        ceiling: Capture,
    ) -> CommandSpan {
        match &self.state {
            Some(state) => {
                let parent = live::current_or(Some(state.cx.clone()));
                start(state, parent, program, args, ceiling)
            }
            None => CommandSpan { cx: None },
        }
    }
}

fn start(
    state: &State,
    parent: Context,
    program: &OsStr,
    args: &[OsString],
    ceiling: Capture,
) -> CommandSpan {
    let level = ceiling.lowered_by(state.requested.as_deref());
    let name = base_name(program);
    let attributes = attributes(name.clone(), program, args, level);
    let tracer = root::tracer(&state.pipelines.tracer);
    let span = tracer
        .span_builder(name)
        .with_kind(SpanKind::Client)
        .with_attributes(attributes)
        .start_with_context(&tracer, &parent);
    let cx = Some(parent.with_span(span));
    CommandSpan { cx }
}
