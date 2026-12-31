//! Shared OTLP/HTTP exporter setup for every signal.

use std::sync::Arc;

use opentelemetry_otlp::{Protocol, WithExportConfig, WithHttpConfig};
use opentelemetry_sdk::Resource;

use crate::{settings::Settings, signal::Signal, spool::Spool, transport::Transport};

/// What every provider needs to build its exporter.
pub(crate) struct Inputs<'a> {
    pub settings: &'a Settings,
    pub spool: Option<Arc<Spool>>,
    pub resource: Resource,
}

impl Inputs<'_> {
    /// Configures `builder` for `signal`'s destination, or `None` when the
    /// signal has none: protobuf to its URL, and with a spool our client
    /// (spool-only writes to disk; URL and spool spills failures to disk).
    pub fn exporter<B>(&self, builder: B, signal: Signal) -> Option<B>
    where
        B: WithExportConfig + WithHttpConfig,
    {
        let target = self.settings.target(signal)?;
        let timeout = self.settings.flush_timeout;
        // Spool-only: the exporter needs a URL, but our client never sends.
        let endpoint = target
            .url
            .clone()
            .unwrap_or_else(|| format!("http://spool.invalid/v1/{}", signal.name()));
        let builder = builder
            .with_protocol(Protocol::HttpBinary)
            .with_endpoint(endpoint)
            .with_timeout(timeout);
        Some(
            match Transport::for_target(target, self.spool.as_ref(), signal, timeout) {
                Some(transport) => builder.with_http_client(transport),
                None => builder,
            },
        )
    }
}
