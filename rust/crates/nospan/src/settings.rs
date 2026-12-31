//! Decides from the environment whether telemetry is on and where it goes.

use std::{path::PathBuf, time::Duration};

use crate::signal::Signal;

mod env;
mod protocol;
mod target;
mod timeout;

pub(crate) use env::Lookup;
use env::get;
pub(crate) use protocol::note_grpc_fallback;
pub(crate) use target::Target;
use target::target;
use timeout::flush_timeout;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Settings {
    pub traces: Option<Target>,
    pub logs: Option<Target>,
    pub metrics: Option<Target>,
    pub spool: Option<PathBuf>,
    pub flush_timeout: Duration,
    pub capture: Option<String>,
    /// `OTEL_LOG_LEVEL=debug`: print export problems to stderr.
    pub debug: bool,
}

impl Settings {
    /// Whether some signal exports over gRPC.
    #[cfg(feature = "grpc")]
    pub fn uses_grpc(&self) -> bool {
        [&self.traces, &self.logs, &self.metrics]
            .into_iter()
            .flatten()
            .any(|target| target.grpc && target.url.is_some())
    }

    pub fn target(&self, signal: Signal) -> Option<&Target> {
        match signal {
            Signal::Traces => self.traces.as_ref(),
            Signal::Logs => self.logs.as_ref(),
            Signal::Metrics => self.metrics.as_ref(),
        }
    }
}

pub(crate) fn resolve(env: Lookup) -> Settings {
    let disabled = get(env, "OTEL_SDK_DISABLED").is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let spool = get(env, "NOSPAN_SPOOL")
        .filter(|_| !disabled)
        .map(PathBuf::from);
    let target = |signal| (!disabled).then(|| target(env, signal, &spool)).flatten();
    Settings {
        traces: target(Signal::Traces),
        logs: target(Signal::Logs),
        metrics: target(Signal::Metrics),
        spool: spool.clone(),
        flush_timeout: flush_timeout(env),
        capture: get(env, "NOSPAN_CAPTURE"),
        debug: get(env, "OTEL_LOG_LEVEL").is_some_and(|v| v.eq_ignore_ascii_case("debug")),
    }
}

#[cfg(test)]
mod tests;
