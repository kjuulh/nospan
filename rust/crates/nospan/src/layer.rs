//! tracing integration: `tracing` spans become children of the invocation
//! span, and `tracing` events become OTel log records when logs have a
//! destination.

use opentelemetry::{InstrumentationScope, trace::TracerProvider};
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use tracing::Subscriber;
use tracing_subscriber::{Layer, registry::LookupSpan};

use crate::{Telemetry, logs::ScrubbedProvider};

impl Telemetry {
    /// A layer exporting `tracing` spans and events, or `None` when
    /// telemetry is off. `Option<Layer>` is itself a layer, so it composes
    /// either way.
    ///
    /// Events become log records carrying the current trace and span ids.
    /// Before export, values under sensitive names (`token`, `password`, …)
    /// become `REDACTED` and every other string goes through [`crate::scrub`].
    ///
    /// Root `tracing` spans attach to the invocation span on the thread that
    /// called `init`. On other threads, instrument tasks with a span created
    /// on that thread.
    pub fn layer<S>(&self) -> Option<impl Layer<S> + use<S>>
    where
        S: Subscriber + for<'span> LookupSpan<'span> + Send + Sync,
    {
        let pipelines = &self.state.as_ref()?.pipelines;
        let scope = InstrumentationScope::builder("nospan.tracing")
            .with_version(env!("CARGO_PKG_VERSION"))
            .build();
        let tracer = pipelines.tracer.tracer_with_scope(scope);
        let traces = tracing_opentelemetry::layer().with_tracer(tracer);
        // Not `and_then(Option<_>)`: a `None` layer's level hint turns the
        // tracing layer off too.
        let layer: Box<dyn Layer<S> + Send + Sync> = match &pipelines.logger {
            Some(provider) => Box::new(traces.and_then(OpenTelemetryTracingBridge::new(
                &ScrubbedProvider(provider.clone()),
            ))),
            None => Box::new(traces),
        };
        Some(layer)
    }
}
