//! The span that represents the whole invocation.

use opentelemetry::{
    Context, InstrumentationScope,
    trace::{SpanKind, TraceContextExt, Tracer, TracerProvider},
};
use opentelemetry_sdk::trace::{SdkTracer, SdkTracerProvider};

use crate::process;

/// Starts the invocation span as a child of `parent` and returns a context
/// holding it. The name is the executable name until the command path is known.
pub(crate) fn start(provider: &SdkTracerProvider, parent: &Context) -> Context {
    let tracer = tracer(provider);
    let span = tracer
        .span_builder(process::executable_name())
        .with_kind(SpanKind::Internal)
        .with_attributes(process::attributes())
        .start_with_context(&tracer, parent);
    parent.with_span(span)
}

/// The tracer for every span nospan itself starts.
pub(crate) fn tracer(provider: &SdkTracerProvider) -> SdkTracer {
    let scope = InstrumentationScope::builder("nospan")
        .with_version(env!("CARGO_PKG_VERSION"))
        .build();
    provider.tracer_with_scope(scope)
}
