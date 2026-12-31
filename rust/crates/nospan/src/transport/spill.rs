//! Sends over the network. With a spool, batches that fail to send go to
//! the spool instead of being lost.

use opentelemetry_http::{Bytes, HttpClient, Request};

use super::{reply::Reply, report::Report, spool::SpoolClient};

#[derive(Debug)]
pub(crate) struct SpillClient {
    network: Box<dyn HttpClient>,
    spool: Option<SpoolClient>,
    report: Report,
}

impl SpillClient {
    pub fn new(network: Box<dyn HttpClient>, spool: Option<SpoolClient>, report: Report) -> Self {
        Self {
            network,
            spool,
            report,
        }
    }

    /// A network error, 429 or 5xx spills the body. If spilling works the
    /// exporter sees 200 and does not retry (no duplicates in the spool);
    /// if not, it sees the original failure.
    pub async fn send(&self, request: Request<Bytes>) -> Reply {
        let body = request.body().clone();
        let reply = self.network.send_bytes(request).await;
        if !should_spill(&reply) {
            self.report_rejection(&reply);
            return reply;
        }
        self.report.problem(describe(&reply));
        match self.spool.as_ref().map(|spool| spool.store(&body)) {
            Some(Ok(stored)) if stored.status().is_success() => Ok(stored),
            _ => reply,
        }
    }

    fn report_rejection(&self, reply: &Reply) {
        if let Ok(response) = reply {
            if !response.status().is_success() {
                self.report.problem(describe(reply));
            }
        }
    }
}

fn should_spill(reply: &Reply) -> bool {
    match reply {
        Err(_) => true,
        Ok(response) => response.status().as_u16() == 429 || response.status().is_server_error(),
    }
}

fn describe(reply: &Reply) -> String {
    match reply {
        Err(error) => format!("failed: {error}"),
        Ok(response) => format!("rejected with HTTP {}", response.status().as_u16()),
    }
}
