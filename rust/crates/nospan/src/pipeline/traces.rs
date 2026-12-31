//! The tracer provider behind the invocation span and the tracing layer.

use opentelemetry_otlp::SpanExporter;
use opentelemetry_sdk::trace::SdkTracerProvider;

use super::otlp::Inputs;
use crate::signal::Signal;

/// Built whenever telemetry is on; it exports only if traces have a
/// destination. `None` if the trace exporter cannot be built.
pub(crate) fn provider(inputs: &Inputs) -> Option<SdkTracerProvider> {
    let mut builder = SdkTracerProvider::builder().with_resource(inputs.resource.clone());
    if let Some(exporter) = inputs.exporter(SpanExporter::builder().with_http(), Signal::Traces) {
        builder = builder.with_batch_exporter(exporter.build().ok()?);
    }
    Some(builder.build())
}
