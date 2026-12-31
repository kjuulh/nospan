//! Sends over the network; batches that fail to send go to the spool.

use opentelemetry_http::{Bytes, HttpClient, Request};

use super::{reply::Reply, spool::SpoolClient};

#[derive(Debug)]
pub(crate) struct SpillClient {
    network: Box<dyn HttpClient>,
    spool: SpoolClient,
}

impl SpillClient {
    pub fn new(network: Box<dyn HttpClient>, spool: SpoolClient) -> Self {
        Self { network, spool }
    }

    /// A network error, 429 or 5xx spills the body. If spilling works the
    /// exporter sees 200 and does not retry (no duplicates in the spool);
    /// if the spool is full it sees the original failure.
    pub async fn send(&self, request: Request<Bytes>) -> Reply {
        let body = request.body().clone();
        let reply = self.network.send_bytes(request).await;
        if !should_spill(&reply) {
            return reply;
        }
        match self.spool.store(&body) {
            Ok(stored) if stored.status().is_success() => Ok(stored),
            _ => reply,
        }
    }
}

fn should_spill(reply: &Reply) -> bool {
    match reply {
        Err(_) => true,
        Ok(response) => response.status().as_u16() == 429 || response.status().is_server_error(),
    }
}
