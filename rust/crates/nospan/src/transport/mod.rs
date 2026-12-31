//! HTTP clients handed to the OTLP exporters: write bodies to the spool, or
//! send them and spill failures to the spool.

mod network;
mod reply;
mod spill;
mod spool;

use std::{sync::Arc, time::Duration};

use opentelemetry_http::{Bytes, HttpClient, Request};

use crate::{settings::Target, signal::Signal, spool::Spool};

use reply::BoxedReply;
use spill::SpillClient;
use spool::SpoolClient;

/// The client for one signal's exporter. `None` keeps the exporter's own
/// network client (URL only, no spool).
#[derive(Debug)]
pub(crate) enum Transport {
    Spool(SpoolClient),
    Spill(SpillClient),
}

impl Transport {
    pub fn for_target(
        target: &Target,
        spool: Option<&Arc<Spool>>,
        signal: Signal,
        timeout: Duration,
    ) -> Option<Self> {
        let spool = SpoolClient::new(spool?.clone(), signal);
        match target.url {
            None => Some(Transport::Spool(spool)),
            Some(_) => Some(Transport::Spill(SpillClient::new(
                network::client(timeout)?,
                spool,
            ))),
        }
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
