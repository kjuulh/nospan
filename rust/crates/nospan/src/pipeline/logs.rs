//! The logger provider behind the tracing → OTel log bridge.

use opentelemetry_otlp::LogExporter;
use opentelemetry_sdk::logs::SdkLoggerProvider;

use super::otlp::Inputs;
use crate::signal::Signal;

/// A batch-exporting provider when logs have a destination. `None` when
/// they don't, or the exporter cannot be built: logs never stop traces.
pub(crate) fn provider(inputs: &Inputs) -> Option<SdkLoggerProvider> {
    let exporter = inputs
        .exporter(LogExporter::builder().with_http(), Signal::Logs)?
        .build()
        .ok()?;
    let provider = SdkLoggerProvider::builder()
        .with_resource(inputs.resource.clone())
        .with_batch_exporter(exporter)
        .build();
    Some(provider)
}
