//! Passing the current trace context to child processes.

use std::process::Command;

use opentelemetry::{Context, propagation::TextMapPropagator, trace::TraceContextExt};

use crate::carrier::{inject, normalize_key, propagator};

/// `TRACEPARENT`/`TRACESTATE`/`BAGGAGE` for a child of the current span.
/// Empty when telemetry is off, so the child inherits whatever context this
/// process received.
pub fn child_env() -> Vec<(String, String)> {
    let cx = current();
    if !cx.span().span_context().is_valid() {
        return Vec::new();
    }
    inject(&cx)
}

/// Makes `cmd` a child of the current span. Inherited context variables are
/// replaced, so the child does not attach to this process's parent. Does
/// nothing when telemetry is off.
pub fn propagate(cmd: &mut Command) {
    let pairs = child_env();
    if pairs.is_empty() {
        return;
    }
    for field in propagator().fields() {
        cmd.env_remove(normalize_key(field));
    }
    cmd.envs(pairs);
}

#[cfg(feature = "tracing")]
fn current() -> Context {
    use tracing_opentelemetry::OpenTelemetrySpanExt;
    let cx = tracing::Span::current().context();
    if cx.span().span_context().is_valid() {
        cx
    } else {
        Context::current()
    }
}

#[cfg(not(feature = "tracing"))]
fn current() -> Context {
    Context::current()
}
