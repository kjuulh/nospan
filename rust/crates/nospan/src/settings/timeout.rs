//! The flush deadline for `finish`.

use std::time::Duration;

use super::env::{Lookup, get};
use crate::signal::Signal;

/// Used when no `OTEL_EXPORTER_OTLP_{TRACES_,}TIMEOUT` is set.
const DEFAULT_FLUSH: Duration = Duration::from_secs(2);

/// `OTEL_EXPORTER_OTLP_TRACES_TIMEOUT`, else `OTEL_EXPORTER_OTLP_TIMEOUT`,
/// in milliseconds; 0 and junk mean the default.
pub(super) fn flush_timeout(env: Lookup) -> Duration {
    [
        Signal::Traces.timeout_var().as_str(),
        "OTEL_EXPORTER_OTLP_TIMEOUT",
    ]
    .iter()
    .find_map(|key| get(env, key)?.parse::<u64>().ok())
    .filter(|ms| *ms > 0)
    .map_or(DEFAULT_FLUSH, Duration::from_millis)
}
