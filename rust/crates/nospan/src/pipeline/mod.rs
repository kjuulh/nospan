//! The SDK providers for one invocation, built only when a destination is set.

mod otlp;
mod resource;

use std::{sync::Arc, time::Duration};

use opentelemetry_otlp::SpanExporter;
use opentelemetry_sdk::{Resource, trace::SdkTracerProvider};

use crate::{
    Config,
    settings::{Lookup, Settings},
    signal::Signal,
    spool::Spool,
};

/// Every provider the invocation exports through.
pub(crate) struct Pipelines {
    /// Always present when telemetry is on, so logs and child processes get
    /// trace ids even if traces themselves are not exported.
    pub tracer: SdkTracerProvider,
}

/// What every provider needs to build its exporter.
pub(crate) struct Inputs<'a> {
    pub settings: &'a Settings,
    pub spool: Option<Arc<Spool>>,
    pub resource: Resource,
}

impl Pipelines {
    /// `None` when no signal has a destination, or an exporter cannot be
    /// built (for example an invalid URL). Telemetry never fails the tool.
    pub fn build(config: &Config, settings: &Settings, env: Lookup) -> Option<Self> {
        settings.traces.as_ref()?;
        let inputs = Inputs {
            settings,
            spool: settings.spool.clone().map(|dir| Arc::new(Spool::new(dir))),
            resource: resource::build(config, env),
        };
        Some(Self {
            tracer: tracer(&inputs)?,
        })
    }

    /// Flushes and stops every provider within `timeout`.
    pub fn shutdown(&self, timeout: Duration) {
        let _ = self.tracer.shutdown_with_timeout(timeout);
    }
}

fn tracer(inputs: &Inputs) -> Option<SdkTracerProvider> {
    let mut builder = SdkTracerProvider::builder().with_resource(inputs.resource.clone());
    if let Some(target) = &inputs.settings.traces {
        let exporter = otlp::configure(
            SpanExporter::builder().with_http(),
            target,
            inputs.spool.as_ref(),
            Signal::Traces,
            inputs.settings.flush_timeout,
        )
        .build()
        .ok()?;
        builder = builder.with_batch_exporter(exporter);
    }
    Some(builder.build())
}
