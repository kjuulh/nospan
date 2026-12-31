//! The two instruments, with the library's names, units and buckets.

use opentelemetry::{
    InstrumentationScope,
    metrics::{Counter, Histogram, MeterProvider},
};
use opentelemetry_sdk::metrics::SdkMeterProvider;

/// Bucket bounds in seconds, the same as the Go library's: the SDK
/// defaults are tuned for milliseconds, and commands can run for minutes.
const BUCKETS: [f64; 16] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0,
];

/// `nospan.command.duration` (s) and `nospan.command.invocations`.
pub(super) fn create(provider: &SdkMeterProvider) -> (Histogram<f64>, Counter<u64>) {
    let scope = InstrumentationScope::builder("nospan")
        .with_version(env!("CARGO_PKG_VERSION"))
        .build();
    let meter = provider.meter_with_scope(scope);
    let duration = meter
        .f64_histogram("nospan.command.duration")
        .with_unit("s")
        .with_description("Duration of the CLI invocation.")
        .with_boundaries(BUCKETS.to_vec())
        .build();
    let invocations = meter
        .u64_counter("nospan.command.invocations")
        .with_description("Number of CLI invocations.")
        .build();
    (duration, invocations)
}
