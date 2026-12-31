//! Where each signal goes.

use std::path::PathBuf;

use super::{
    env::{Lookup, get},
    protocol::wants_grpc,
};
use crate::signal::Signal;

/// Where one signal goes: an OTLP URL, a spool directory, or both (the
/// spool then only receives batches that fail to send).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub url: Option<String>,
    pub spool: Option<PathBuf>,
    /// Export to `url` over OTLP/gRPC (the `grpc` feature) instead of
    /// OTLP/HTTP protobuf. The spool always gets HTTP bodies.
    pub grpc: bool,
}

/// A signal is on when its exporter is `otlp` (the default) and it has a
/// URL or a spool. A signal-specific endpoint is used as-is; the generic one
/// gets `/v1/<signal>` appended, except for gRPC.
pub(super) fn target(env: Lookup, signal: Signal, spool: &Option<PathBuf>) -> Option<Target> {
    let exporter = get(env, &signal.exporter_var()).map(|v| v.to_ascii_lowercase());
    if exporter.is_some_and(|e| e != "otlp") {
        return None;
    }
    let grpc = cfg!(feature = "grpc") && wants_grpc(env, signal);
    let url = get(env, &signal.endpoint_var()).or_else(|| {
        let base = get(env, "OTEL_EXPORTER_OTLP_ENDPOINT")?;
        let base = base.trim_end_matches('/');
        Some(match grpc {
            true => base.to_owned(),
            false => format!("{base}/v1/{}", signal.name()),
        })
    });
    (url.is_some() || spool.is_some()).then(|| Target {
        url,
        spool: spool.clone(),
        grpc,
    })
}
