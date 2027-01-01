//! The process's live invocation, for code deep in a tool that holds no
//! [`crate::Telemetry`] handle, and the context new work hangs under.

use std::sync::{Arc, PoisonError, RwLock};

use opentelemetry::{Context, trace::TraceContextExt};

use crate::state::State;

static CURRENT: RwLock<Option<Arc<State>>> = RwLock::new(None);

/// Makes `state` the process's invocation; a later `init` replaces it.
pub(crate) fn install(state: &Arc<State>) {
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = Some(state.clone());
}

/// The invocation, when telemetry is on.
pub(crate) fn state() -> Option<Arc<State>> {
    CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// The current tracing span's context, else this thread's active context,
/// else the invocation span's: so work on threads `init` never saw (tokio
/// workers) still joins the invocation's trace.
pub(crate) fn current_context() -> Context {
    current_or(state().map(|state| state.cx.clone()))
}

/// The current tracing span's or thread's context, else `invocation`.
pub(crate) fn current_or(invocation: Option<Context>) -> Context {
    let cx = active();
    if cx.span().span_context().is_valid() {
        return cx;
    }
    invocation.unwrap_or(cx)
}

#[cfg(feature = "tracing")]
fn active() -> Context {
    use tracing_opentelemetry::OpenTelemetrySpanExt;
    let cx = tracing::Span::current().context();
    if cx.span().span_context().is_valid() {
        cx
    } else {
        Context::current()
    }
}

#[cfg(not(feature = "tracing"))]
fn active() -> Context {
    Context::current()
}
