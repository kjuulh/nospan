//! Writes request bodies to the spool instead of the network.

use std::sync::Arc;

use opentelemetry_http::{Bytes, Request};

use super::{
    reply::{Reply, status},
    report::Report,
};
use crate::spool::Spool;

/// A full spool answers 507, which the exporter does not retry.
const INSUFFICIENT_STORAGE: u16 = 507;

#[derive(Debug, Clone)]
pub(crate) struct SpoolClient {
    spool: Arc<Spool>,
    report: Report,
}

impl SpoolClient {
    pub fn new(spool: Arc<Spool>, report: Report) -> Self {
        Self { spool, report }
    }

    /// Writes the body and answers 200, or 507 if it was dropped.
    pub fn send(&self, request: Request<Bytes>) -> Reply {
        self.store(request.body())
    }

    pub fn store(&self, body: &Bytes) -> Reply {
        match self.spool.write(self.report.signal, body) {
            Ok(()) => status(200),
            Err(error) => {
                self.report.problem(format_args!("batch dropped: {error}"));
                status(INSUFFICIENT_STORAGE)
            }
        }
    }
}
