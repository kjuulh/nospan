//! The tracer provider behind the invocation span and the tracing layer.

mod attributes;
mod scrubbing;

use opentelemetry_otlp::{ExporterBuildError, SpanExporter};
use opentelemetry_sdk::trace::{BatchSpanProcessor, SdkTracerProvider};

use super::otlp::{Inputs, otlp_exporter};
use crate::signal::Signal;

/// Built whenever telemetry is on; it exports only if traces have a
/// destination, every span scrubbed first. `None` if the trace exporter
/// cannot be built.
pub(crate) fn provider(inputs: &Inputs) -> Option<SdkTracerProvider> {
    let builder = SdkTracerProvider::builder().with_resource(inputs.resource.clone());
    let builder = match exporter(inputs) {
        Some(exporter) => {
            let batch = BatchSpanProcessor::builder(exporter.ok()?).build();
            builder.with_span_processor(scrubbing::Scrubbing(batch))
        }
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

#[cfg(test)]
mod tests;
