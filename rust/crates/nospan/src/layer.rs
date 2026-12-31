//! tracing integration: `tracing` spans become children of the invocation span.

use opentelemetry::{InstrumentationScope, trace::TracerProvider};
use opentelemetry_sdk::trace::SdkTracer;
use tracing::Subscriber;
use tracing_opentelemetry::OpenTelemetryLayer;
use tracing_subscriber::registry::LookupSpan;

use crate::Telemetry;

impl Telemetry {
    /// A layer exporting `tracing` spans, or `None` when telemetry is off.
    /// `Option<Layer>` is itself a layer, so it composes either way.
    ///
    /// Root `tracing` spans attach to the invocation span on the thread that
    /// called `init`. On other threads, instrument tasks with a span created
    /// on that thread.
    pub fn layer<S>(&self) -> Option<OpenTelemetryLayer<S, SdkTracer>>
    where
        S: Subscriber + for<'span> LookupSpan<'span>,
    {
        let state = self.state.as_ref()?;
        let scope = InstrumentationScope::builder("nospan.tracing")
            .with_version(env!("CARGO_PKG_VERSION"))
            .build();
        let tracer = state.pipelines.tracer.tracer_with_scope(scope);
        Some(tracing_opentelemetry::layer().with_tracer(tracer))
    }
}
