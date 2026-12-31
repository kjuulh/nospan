//! The SDK providers for one invocation, built only when a destination is set.

#[cfg(feature = "tracing")]
mod logs;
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
    #[cfg(feature = "tracing")]
    pub logger: Option<opentelemetry_sdk::logs::SdkLoggerProvider>,
}

/// What every provider needs to build its exporter.
pub(crate) struct Inputs<'a> {
    pub settings: &'a Settings,
    pub spool: Option<Arc<Spool>>,
    pub resource: Resource,
}

impl Pipelines {
    /// `None` when no signal has a destination, or the trace exporter cannot
    /// be built (for example an invalid URL). Telemetry never fails the tool.
    pub fn build(config: &Config, settings: &Settings, env: Lookup) -> Option<Self> {
        if !has_destination(settings) {
            return None;
        }
        let inputs = Inputs {
            settings,
            spool: settings.spool.clone().map(|dir| Arc::new(Spool::new(dir))),
            resource: resource::build(config, env),
        };
        Some(Self {
            tracer: tracer(&inputs)?,
            #[cfg(feature = "tracing")]
            logger: logs::provider(&inputs),
        })
    }

    /// Flushes and stops every provider in parallel, each within `timeout`,
    /// so a slow endpoint costs the deadline once, not once per signal.
    pub fn shutdown(&self, timeout: Duration) {
        #[cfg_attr(not(feature = "tracing"), allow(unused_mut))]
        let mut jobs: Vec<Job> = vec![Box::new(move || {
            let _ = self.tracer.shutdown_with_timeout(timeout);
        })];
        #[cfg(feature = "tracing")]
        if let Some(logger) = &self.logger {
            jobs.push(Box::new(move || {
                let _ = logger.shutdown_with_timeout(timeout);
            }));
        }
        std::thread::scope(|scope| {
            for job in jobs {
                scope.spawn(job);
            }
        });
    }
}

/// One provider's shutdown, run on its own thread.
type Job<'a> = Box<dyn FnOnce() + Send + 'a>;

fn has_destination(settings: &Settings) -> bool {
    let logs = cfg!(feature = "tracing") && settings.logs.is_some();
    settings.traces.is_some() || logs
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
