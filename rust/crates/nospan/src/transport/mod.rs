//! HTTP clients handed to the OTLP exporters: write bodies to the spool, or
//! send them, spill failures to the spool and report problems.

mod network;
mod reply;
mod report;
mod spill;
mod spool;

use std::sync::Arc;

use opentelemetry_http::{Bytes, HttpClient, Request};

use crate::{
    settings::{Settings, Target},
    signal::Signal,
    spool::Spool,
};

use reply::BoxedReply;
use report::Report;
use spill::SpillClient;
use spool::SpoolClient;

/// The client for one signal's exporter.
#[derive(Debug)]
pub(crate) enum Transport {
    Spool(SpoolClient),
    Spill(SpillClient),
}

impl Transport {
    /// Spool-only writes to disk. With a URL, our own network client, so
    /// failures can spill (with a spool) and be reported. `None` only if the
    /// network client cannot be built; the exporter then uses its own.
    pub fn for_target(
        target: &Target,
        spool: Option<&Arc<Spool>>,
        signal: Signal,
        settings: &Settings,
    ) -> Option<Self> {
        let report = Report {
            signal,
            debug: settings.debug,
        };
        let spool = spool.map(|spool| SpoolClient::new(spool.clone(), report));
        let Some(_) = target.url else {
            return spool.map(Transport::Spool);
        };
        let network = network::client(settings.flush_timeout)?;
        Some(Transport::Spill(SpillClient::new(network, spool, report)))
    }
}

impl HttpClient for Transport {
    fn send_bytes<'life0, 'async_trait>(
        &'life0 self,
        request: Request<Bytes>,
    ) -> BoxedReply<'async_trait>
    where
        'life0: 'async_trait,
        Self: 'async_trait,
    {
        Box::pin(async move {
            match self {
                Transport::Spool(client) => client.send(request),
                Transport::Spill(client) => client.send(request).await,
            }
        })
    }
}

#[cfg(test)]
mod tests;
