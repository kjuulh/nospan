//! The tracer provider behind the invocation span and the tracing layer.

use opentelemetry_otlp::{ExporterBuildError, SpanExporter};
use opentelemetry_sdk::trace::SdkTracerProvider;

use super::otlp::{Inputs, otlp_exporter};
use crate::signal::Signal;

/// Built whenever telemetry is on; it exports only if traces have a
/// destination. `None` if the trace exporter cannot be built.
pub(crate) fn provider(inputs: &Inputs) -> Option<SdkTracerProvider> {
    let builder = SdkTracerProvider::builder().with_resource(inputs.resource.clone());
    let builder = match exporter(inputs) {
        Some(exporter) => builder.with_batch_exporter(exporter.ok()?),
        None => builder,
    };
    Some(builder.build())
}

/// `None` without a destination; an error if it cannot be built.
fn exporter(inputs: &Inputs) -> Option<Result<SpanExporter, ExporterBuildError>> {
    Some(otlp_exporter!(
        inputs,
        Signal::Traces,
        SpanExporter::builder()
    ))
}
