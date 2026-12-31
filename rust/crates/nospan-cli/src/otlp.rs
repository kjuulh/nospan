//! Where `ship` sends each signal, following the OTLP exporter env rules.

use std::time::Duration;

use crate::{percent::decode, spool::Signal};

/// Reads one environment variable.
pub type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Default `OTEL_EXPORTER_OTLP_TIMEOUT`, per the SDK spec.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// The URL, headers and timeout for one signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub timeout: Duration,
}

/// Resolves the target for `signal`.
///
/// `--endpoint` is a base URL and gets `/v1/<signal>` appended, like
/// `OTEL_EXPORTER_OTLP_ENDPOINT`. Without it, the signal-specific endpoint is
/// used as-is, then the generic one with `/v1/<signal>` appended. Returns
/// `None` if no endpoint is configured.
pub fn target(signal: Signal, endpoint: Option<&str>, env: Lookup) -> Option<Target> {
    let name = signal.as_str();
    let upper = name.to_ascii_uppercase();
    let with_path = |base: &str| format!("{}/v1/{name}", base.trim_end_matches('/'));
    let url = match endpoint {
        Some(base) => with_path(base),
        None => get(env, &format!("OTEL_EXPORTER_OTLP_{upper}_ENDPOINT"))
            .or_else(|| get(env, "OTEL_EXPORTER_OTLP_ENDPOINT").map(|b| with_path(&b)))?,
    };
    let headers = setting(env, &upper, "HEADERS");
    Some(Target {
        url,
        headers: headers.map_or_else(Vec::new, |raw| parse_headers(&raw)),
        timeout: timeout(env, &upper),
    })
}

/// `OTEL_EXPORTER_OTLP_<SIGNAL>_<key>`, else `OTEL_EXPORTER_OTLP_<key>`.
fn setting(env: Lookup, signal: &str, key: &str) -> Option<String> {
    get(env, &format!("OTEL_EXPORTER_OTLP_{signal}_{key}"))
        .or_else(|| get(env, &format!("OTEL_EXPORTER_OTLP_{key}")))
}

fn timeout(env: Lookup, signal: &str) -> Duration {
    setting(env, signal, "TIMEOUT")
        .and_then(|ms| ms.parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .map_or(DEFAULT_TIMEOUT, Duration::from_millis)
}

/// Parses `key1=value1,key2=value2` (W3C baggage format, values
/// percent-encoded). Entries without `=` or with an empty key are skipped.
pub fn parse_headers(raw: &str) -> Vec<(String, String)> {
    raw.split(',')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            let key = key.trim();
            (!key.is_empty()).then(|| (key.to_owned(), decode(value.trim())))
        })
        .collect()
}

fn get(env: Lookup, key: &str) -> Option<String> {
    env(key).filter(|v| !v.trim().is_empty())
}
