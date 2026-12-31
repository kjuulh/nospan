//! Decides from the environment whether telemetry is on and where it goes.

use std::{path::PathBuf, time::Duration};

use crate::signal::Signal;

/// Reads one environment variable.
pub(crate) type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Where one signal goes: an OTLP URL, a spool directory, or both (the
/// spool then only receives batches that fail to send).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub url: Option<String>,
    pub spool: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Settings {
    pub traces: Option<Target>,
    pub logs: Option<Target>,
    pub metrics: Option<Target>,
    pub spool: Option<PathBuf>,
    pub flush_timeout: Duration,
    pub capture: Option<String>,
}

impl Settings {
    pub fn target(&self, signal: Signal) -> Option<&Target> {
        match signal {
            Signal::Traces => self.traces.as_ref(),
            Signal::Logs => self.logs.as_ref(),
            Signal::Metrics => self.metrics.as_ref(),
        }
    }
}

const DEFAULT_FLUSH: Duration = Duration::from_secs(2);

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
    }
}

/// A signal is on when its exporter is `otlp` (the default) and it has a
/// URL or a spool. A signal-specific endpoint is used as-is; the generic one
/// gets `/v1/<signal>` appended.
fn target(env: Lookup, signal: Signal, spool: &Option<PathBuf>) -> Option<Target> {
    let exporter = get(env, &signal.exporter_var()).map(|v| v.to_ascii_lowercase());
    if exporter.is_some_and(|e| e != "otlp") {
        return None;
    }
    let url = get(env, &signal.endpoint_var()).or_else(|| {
        let base = get(env, "OTEL_EXPORTER_OTLP_ENDPOINT")?;
        Some(format!(
            "{}/v1/{}",
            base.trim_end_matches('/'),
            signal.name()
        ))
    });
    (url.is_some() || spool.is_some()).then(|| Target {
        url,
        spool: spool.clone(),
    })
}

fn flush_timeout(env: Lookup) -> Duration {
    [
        Signal::Traces.timeout_var().as_str(),
        "OTEL_EXPORTER_OTLP_TIMEOUT",
    ]
    .iter()
    .find_map(|key| get(env, key)?.parse::<u64>().ok())
    .filter(|ms| *ms > 0)
    .map_or(DEFAULT_FLUSH, Duration::from_millis)
}

fn get(env: Lookup, key: &str) -> Option<String> {
    env(key)
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests;
