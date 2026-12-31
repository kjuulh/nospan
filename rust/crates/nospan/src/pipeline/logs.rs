//! The logger provider behind the tracing → OTel log bridge.

use opentelemetry_otlp::LogExporter;
use opentelemetry_sdk::logs::SdkLoggerProvider;

use super::{Inputs, otlp};
use crate::signal::Signal;

/// A batch-exporting provider when logs have a destination. `None` when
/// they don't, or the exporter cannot be built: logs never stop traces.
pub(crate) fn provider(inputs: &Inputs) -> Option<SdkLoggerProvider> {
    let target = inputs.settings.logs.as_ref()?;
    let exporter = otlp::configure(
        LogExporter::builder().with_http(),
        target,
        inputs.spool.as_ref(),
        Signal::Logs,
        inputs.settings.flush_timeout,
    )
    .build()
    .ok()?;
    let provider = SdkLoggerProvider::builder()
        .with_resource(inputs.resource.clone())
        .with_batch_exporter(exporter)
        .build();
    Some(provider)
}
