//! The SDK providers for one invocation, built only when a destination is set.

#[cfg(feature = "grpc")]
mod grpc;
#[cfg(feature = "tracing")]
mod logs;
#[cfg(feature = "metrics")]
mod metrics;
mod otlp;
mod resource;
mod traces;

use std::{sync::Arc, time::Duration};

use opentelemetry_sdk::trace::SdkTracerProvider;

use crate::{
    Config,
    settings::{self, Lookup, Settings},
    spool::Spool,
};

/// Every provider the invocation exports through.
pub(crate) struct Pipelines {
    /// Always present when telemetry is on, so logs and child processes get
    /// trace ids even if traces themselves are not exported.
    pub tracer: SdkTracerProvider,
    /// Shared by every signal; holds the drop count.
    pub spool: Option<Arc<Spool>>,
    #[cfg(feature = "tracing")]
    pub logger: Option<opentelemetry_sdk::logs::SdkLoggerProvider>,
    /// The least severe `tracing` level the layer exports.
    #[cfg(feature = "tracing")]
    pub trace_level: tracing::Level,
    #[cfg(feature = "metrics")]
    pub metrics: Option<metrics::Metrics>,
}

impl Pipelines {
    /// `None` when no signal has a destination, or the trace exporter cannot
    /// be built (for example an invalid URL). Telemetry never fails the tool.
    pub fn build(config: &Config, settings: &Settings, env: Lookup) -> Option<Self> {
        if !has_destination(settings, config) {
            return None;
        }
        settings::note_grpc_fallback(env, settings.debug);
        let inputs = otlp::Inputs {
            settings,
            spool: settings.spool.clone().map(|dir| Arc::new(Spool::new(dir))),
            resource: resource::build(config, env),
            #[cfg(feature = "grpc")]
            runtime: settings.uses_grpc().then(grpc::Runtime::start).flatten(),
        };
        Some(Self {
            tracer: traces::provider(&inputs)?,
            spool: inputs.spool.clone(),
            #[cfg(feature = "tracing")]
            logger: logs::provider(&inputs),
            #[cfg(feature = "tracing")]
            trace_level: config.trace_level,
            #[cfg(feature = "metrics")]
            metrics: config
                .metrics
                .then(|| metrics::Metrics::build(&inputs))
                .flatten(),
        })
    }

    /// Flushes and stops every provider in parallel, each within `timeout`,
    /// so a slow endpoint costs the deadline once, not once per signal.
    pub fn shutdown(&self, timeout: Duration) {
        #[cfg_attr(not(any(feature = "tracing", feature = "metrics")), allow(unused_mut))]
        let mut jobs: Vec<Job> = vec![Box::new(move || {
            let _ = self.tracer.shutdown_with_timeout(timeout);
        })];
        #[cfg(feature = "tracing")]
        if let Some(logger) = &self.logger {
            jobs.push(Box::new(move || {
                let _ = logger.shutdown_with_timeout(timeout);
            }));
        }
        #[cfg(feature = "metrics")]
        if let Some(metrics) = &self.metrics {
            jobs.push(Box::new(move || {
                let _ = metrics.provider.shutdown_with_timeout(timeout);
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

fn has_destination(settings: &Settings, config: &Config) -> bool {
    let logs = cfg!(feature = "tracing") && settings.logs.is_some();
    let metrics = cfg!(feature = "metrics") && config.metrics && settings.metrics.is_some();
    settings.traces.is_some() || logs || metrics
}
