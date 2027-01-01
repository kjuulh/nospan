//! Shared OTLP exporter setup for every signal: HTTP protobuf through our
//! client, or gRPC (feature `grpc`) for direct export only.

mod exporter;
mod http;

use std::sync::Arc;

use opentelemetry_sdk::Resource;

pub(crate) use exporter::otlp_exporter;
pub(crate) use http::HttpWire;

#[cfg(feature = "grpc")]
use super::grpc::GrpcWire;
use crate::{
    settings::{Settings, Target},
    signal::Signal,
    spool::Spool,
    transport::Transport,
};

/// What every provider needs to build its exporter.
pub(crate) struct Inputs<'a> {
    pub settings: &'a Settings,
    pub spool: Option<Arc<Spool>>,
    pub resource: Resource,
    /// Present when some signal exports over gRPC.
    #[cfg(feature = "grpc")]
    pub runtime: Option<super::grpc::Runtime>,
}

/// How one signal's exporter reaches its destination.
pub(crate) enum Wire {
    Http(HttpWire),
    #[cfg(feature = "grpc")]
    Grpc(GrpcWire),
}

impl Inputs<'_> {
    /// `None` when the signal has no destination. gRPC only with a URL;
    /// spool-only always writes HTTP bodies.
    pub fn wire(&self, signal: Signal) -> Option<Wire> {
        let target = self.settings.target(signal)?;
        #[cfg(feature = "grpc")]
        if let (true, Some(endpoint)) = (target.grpc, &target.url) {
            return self.grpc_wire(endpoint);
        }
        Some(Wire::Http(self.http_wire(target, signal)))
    }

    fn http_wire(&self, target: &Target, signal: Signal) -> HttpWire {
        // Spool-only: the exporter needs a URL, but our client never sends.
        let endpoint = target
            .url
            .clone()
            .unwrap_or_else(|| format!("http://spool.invalid/v1/{}", signal.name()));
        HttpWire {
            endpoint,
            timeout: self.settings.flush_timeout,
            transport: Transport::for_target(target, self.spool.as_ref(), signal, self.settings),
        }
    }

    /// `None` if the runtime could not be started, or the endpoint is https
    /// with no TLS provider: the signal is dropped.
    #[cfg(feature = "grpc")]
    fn grpc_wire(&self, endpoint: &str) -> Option<Wire> {
        if !super::grpc::tls_usable(endpoint) {
            return None;
        }
        Some(Wire::Grpc(GrpcWire {
            endpoint: endpoint.to_owned(),
            timeout: self.settings.flush_timeout,
            runtime: self.runtime.clone()?,
        }))
    }
}
