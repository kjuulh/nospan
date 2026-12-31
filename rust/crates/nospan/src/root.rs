//! The span that represents the whole invocation.

use opentelemetry::{
    Context, InstrumentationScope,
    trace::{SpanKind, TraceContextExt, Tracer, TracerProvider},
};
use opentelemetry_sdk::trace::{SdkTracer, SdkTracerProvider};

use crate::{cicd, process, settings::Lookup};

/// Starts the invocation span as a child of `parent` and returns a context
/// holding it. The name is the executable name until the command path is
/// known. Process attributes, plus `cicd.*`/`vcs.*` when `env` is a CI's.
pub(crate) fn start(provider: &SdkTracerProvider, parent: &Context, env: Lookup) -> Context {
    let tracer = tracer(provider);
    let mut attributes = process::attributes();
    attributes.extend(cicd::attributes(env));
    let span = tracer
        .span_builder(process::executable_name())
        .with_kind(SpanKind::Internal)
        .with_attributes(attributes)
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
