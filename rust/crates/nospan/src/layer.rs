//! tracing integration: `tracing` spans become children of the invocation
//! span, and `tracing` events become OTel log records when logs have a
//! destination.

mod ambient;
mod filter;

use opentelemetry::{InstrumentationScope, trace::TracerProvider};
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use tracing::Subscriber;
use tracing_subscriber::{Layer, registry::LookupSpan};

use crate::{Telemetry, logs::ScrubbedProvider};
use ambient::{Attach, Detach};

impl Telemetry {
    /// A layer exporting `tracing` spans and events, or `None` when
    /// telemetry is off. `Option<Layer>` is itself a layer, so it composes
    /// either way.
    ///
    /// Events become log records carrying the current trace and span ids.
    /// Before export, values under sensitive names (`token`, `password`, …)
    /// become `REDACTED` and every other string goes through [`crate::scrub`];
    /// span fields, span events and status messages get the same rule.
    ///
    /// Root `tracing` spans, and events outside any span, attach to the
    /// invocation span on every thread, unless an OTel span is already
    /// current there. Explicit roots (`parent: None`) start a new trace.
    ///
    /// Exports INFO and above ([`crate::Config::trace_level`] changes it),
    /// never the export stack's own targets (`hyper`, `reqwest`, `h2`,
    /// `tonic`, `tower`, `rustls`, `opentelemetry*`).
    pub fn layer<S>(&self) -> Option<impl Layer<S> + use<S>>
    where
        S: Subscriber + for<'span> LookupSpan<'span> + Send + Sync,
    {
        let state = self.state.as_ref()?;
        let pipelines = &state.pipelines;
        let scope = InstrumentationScope::builder("nospan.tracing")
            .with_version(env!("CARGO_PKG_VERSION"))
            .build();
        let tracer = pipelines.tracer.tracer_with_scope(scope);
        let traces =
            Attach(state.cx.clone()).and_then(tracing_opentelemetry::layer().with_tracer(tracer));
        // Not `and_then(Option<_>)`: a `None` layer's level hint turns the
        // tracing layer off too.
        let layer: Box<dyn Layer<S> + Send + Sync> = match &pipelines.logger {
            Some(provider) => Box::new(
                traces
                    .and_then(OpenTelemetryTracingBridge::new(&ScrubbedProvider(
                        provider.clone(),
                    )))
                    .and_then(Detach),
            ),
            None => Box::new(traces.and_then(Detach)),
        };
        Some(layer.with_filter(filter::targets(pipelines.trace_level)))
    }
}
