//! Where each signal goes.

use std::path::PathBuf;

use super::env::{Lookup, get};
use crate::signal::Signal;

/// Where one signal goes: an OTLP URL, a spool directory, or both (the
/// spool then only receives batches that fail to send).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub url: Option<String>,
    pub spool: Option<PathBuf>,
}

/// A signal is on when its exporter is `otlp` (the default) and it has a
/// URL or a spool. A signal-specific endpoint is used as-is; the generic one
/// gets `/v1/<signal>` appended.
pub(super) fn target(env: Lookup, signal: Signal, spool: &Option<PathBuf>) -> Option<Target> {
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
