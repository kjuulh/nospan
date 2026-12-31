//! Decides from the environment whether telemetry is on and where it goes.

use std::time::Duration;

/// Reads one environment variable.
pub(crate) type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Destination {
    Off,
    Otlp { traces_url: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Settings {
    pub destination: Destination,
    pub flush_timeout: Duration,
    pub capture: Option<String>,
}

const DEFAULT_FLUSH: Duration = Duration::from_secs(2);

pub(crate) fn resolve(env: Lookup) -> Settings {
    Settings {
        destination: destination(env),
        flush_timeout: flush_timeout(env),
        capture: get(env, "NOSPAN_CAPTURE"),
    }
}

fn destination(env: Lookup) -> Destination {
    let disabled = get(env, "OTEL_SDK_DISABLED").is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let exporter = get(env, "OTEL_TRACES_EXPORTER").map(|v| v.to_ascii_lowercase());
    if disabled || exporter.is_some_and(|e| e != "otlp") {
        return Destination::Off;
    }
    if let Some(url) = get(env, "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT") {
        return Destination::Otlp { traces_url: url };
    }
    match get(env, "OTEL_EXPORTER_OTLP_ENDPOINT") {
        Some(base) => Destination::Otlp {
            traces_url: format!("{}/v1/traces", base.trim_end_matches('/')),
        },
        None => Destination::Off,
    }
}

fn flush_timeout(env: Lookup) -> Duration {
    [
        "OTEL_EXPORTER_OTLP_TRACES_TIMEOUT",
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
