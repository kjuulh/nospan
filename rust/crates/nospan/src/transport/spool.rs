//! Writes request bodies to the spool instead of the network.

use std::sync::Arc;

use opentelemetry_http::{Bytes, Request};

use super::reply::{Reply, status};
use crate::{signal::Signal, spool::Spool};

/// A full spool answers 507, which the exporter does not retry.
const INSUFFICIENT_STORAGE: u16 = 507;

#[derive(Debug, Clone)]
pub(crate) struct SpoolClient {
    spool: Arc<Spool>,
    signal: Signal,
}

impl SpoolClient {
    pub fn new(spool: Arc<Spool>, signal: Signal) -> Self {
        Self { spool, signal }
    }

    /// Writes the body and answers 200, or 507 if it was dropped.
    pub fn send(&self, request: Request<Bytes>) -> Reply {
        self.store(request.body())
    }

    pub fn store(&self, body: &Bytes) -> Reply {
        match self.spool.write(self.signal, body) {
            Ok(()) => status(200),
            Err(_) => status(INSUFFICIENT_STORAGE),
        }
    }
}
