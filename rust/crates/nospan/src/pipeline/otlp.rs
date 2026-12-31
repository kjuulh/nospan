//! Shared OTLP/HTTP exporter setup for every signal.

use std::{sync::Arc, time::Duration};

use opentelemetry_otlp::{Protocol, WithExportConfig, WithHttpConfig};

use crate::{settings::Target, signal::Signal, spool::Spool, transport::Transport};

/// Protobuf to the target's URL. With a spool the exporter gets our client:
/// spool-only writes to disk, URL and spool spills failures to disk.
pub(crate) fn configure<B>(
    builder: B,
    target: &Target,
    spool: Option<&Arc<Spool>>,
    signal: Signal,
    timeout: Duration,
) -> B
where
    B: WithExportConfig + WithHttpConfig,
{
    // Spool-only: the exporter needs a URL, but our client never sends.
    let endpoint = target
        .url
        .clone()
        .unwrap_or_else(|| format!("http://spool.invalid/v1/{}", signal.name()));
    let builder = builder
        .with_protocol(Protocol::HttpBinary)
        .with_endpoint(endpoint)
        .with_timeout(timeout);
    match Transport::for_target(target, spool, signal, timeout) {
        Some(transport) => builder.with_http_client(transport),
        None => builder,
    }
}
