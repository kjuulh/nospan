//! Which `tracing` spans and events the layer exports.

use tracing::Level;
use tracing_subscriber::filter::{LevelFilter, Targets};

/// The export stack and the HTTP, gRPC and TLS crates under it, always
/// dropped: their chatter is noise, and exporting it would feed the pipeline
/// its own events. Targets match by prefix, so `opentelemetry` covers
/// `opentelemetry_sdk`, `opentelemetry_otlp` and the rest.
const DROPPED: [&str; 9] = [
    "hyper",
    "hyper_util",
    "reqwest",
    "h2",
    "tonic",
    "tower",
    "rustls",
    "opentelemetry",
    "tracing_opentelemetry",
];

/// `level` and above ([`crate::Config::trace_level`], INFO by default),
/// except the [`DROPPED`] targets.
pub(super) fn targets(level: Level) -> Targets {
    DROPPED
        .iter()
        .fold(Targets::new().with_default(level), |targets, target| {
            targets.with_target(*target, LevelFilter::OFF)
        })
}
