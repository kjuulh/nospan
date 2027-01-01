//! Passing the current trace context to child processes.

use std::process::Command;

use opentelemetry::{Context, propagation::TextMapPropagator, trace::TraceContextExt};

use crate::{
    carrier::{inject, normalize_key, propagator},
    live::current_context,
};

/// `TRACEPARENT`/`TRACESTATE`/`BAGGAGE` for a child of the current span.
/// Empty when telemetry is off, so the child inherits whatever context this
/// process received.
pub fn child_env() -> Vec<(String, String)> {
    let cx = current_context();
    if !cx.span().span_context().is_valid() {
        return Vec::new();
    }
    inject(&cx)
}

/// Makes `cmd` a child of the current span. Inherited context variables are
/// replaced, so the child does not attach to this process's parent. Does
/// nothing when telemetry is off.
pub fn propagate(cmd: &mut Command) {
    replace_context(cmd, child_env());
}

/// Makes `cmd` a child of the span in `cx`; nothing if it holds none.
pub(crate) fn propagate_from(cx: &Context, cmd: &mut Command) {
    if cx.span().span_context().is_valid() {
        replace_context(cmd, inject(cx));
    }
}

fn replace_context(cmd: &mut Command, pairs: Vec<(String, String)>) {
    if pairs.is_empty() {
        return;
    }
    for field in propagator().fields() {
        cmd.env_remove(normalize_key(field));
    }
    cmd.envs(pairs);
}
