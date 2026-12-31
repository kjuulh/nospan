//! Which OTLP protocol each signal speaks.

use super::env::{Lookup, get};
use crate::signal::Signal;

/// `OTEL_EXPORTER_OTLP_<SIGNAL>_PROTOCOL`, else `OTEL_EXPORTER_OTLP_PROTOCOL`,
/// is `grpc`. Anything else, `http/json` included, means http/protobuf.
pub(super) fn wants_grpc(env: Lookup, signal: Signal) -> bool {
    get(env, &signal.protocol_var())
        .or_else(|| get(env, "OTEL_EXPORTER_OTLP_PROTOCOL"))
        .is_some_and(|p| p.eq_ignore_ascii_case("grpc"))
}

/// gRPC was asked for some signal, but the `grpc` feature is off.
pub(super) fn grpc_fallback(env: Lookup) -> bool {
    let signals = [Signal::Traces, Signal::Logs, Signal::Metrics];
    !cfg!(feature = "grpc") && signals.into_iter().any(|s| wants_grpc(env, s))
}

/// Tells a debugging user (`OTEL_LOG_LEVEL=debug`) that gRPC was asked for
/// but isn't built in.
pub(crate) fn note_grpc_fallback(env: Lookup, debug: bool) {
    if debug && grpc_fallback(env) {
        eprintln!(
            "nospan: OTLP protocol grpc needs the `grpc` feature; exporting over http/protobuf"
        );
    }
}
