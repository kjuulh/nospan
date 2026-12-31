//! Starting a command span from the invocation.

use std::ffi::{OsStr, OsString};

use opentelemetry::trace::{SpanKind, TraceContextExt, Tracer};

use super::{
    CommandSpan,
    attributes::{attributes, base_name},
};
use crate::{Capture, Telemetry, root};

impl Telemetry {
    /// Starts a span for running `program` with `args` (without `program`).
    /// The span name and `process.executable.name` are `program`'s base name.
    /// `ceiling` caps what is recorded, and `NOSPAN_CAPTURE` can lower it:
    /// `process.args_count` from [`Capture::Names`], the redacted
    /// `process.command_args` only at [`Capture::Redacted`].
    pub fn start_command(
        &self,
        program: &OsStr,
        args: &[OsString],
        ceiling: Capture,
    ) -> CommandSpan {
        let Some(state) = &self.state else {
            return CommandSpan { cx: None };
        };
        let level = ceiling.lowered_by(state.requested.as_deref());
        let name = base_name(program);
        let attributes = attributes(name.clone(), program, args, level);
        let tracer = root::tracer(&state.pipelines.tracer);
        let span = tracer
            .span_builder(name)
            .with_kind(SpanKind::Client)
            .with_attributes(attributes)
            .start_with_context(&tracer, &state.cx);
        let cx = Some(state.cx.with_span(span));
        CommandSpan { cx }
    }
}
