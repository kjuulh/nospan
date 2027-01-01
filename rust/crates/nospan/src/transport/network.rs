//! The network client every OTLP/HTTP exporter sends through: a blocking
//! reqwest client like the one `opentelemetry-otlp` builds when given none,
//! but with a short connect budget.

use std::time::Duration;

use opentelemetry_http::HttpClient;

mod tls;

/// DNS, TCP connect and TLS handshake together. A collector that can't be
/// reached within this costs the tool no more than this at exit; a
/// reachable one still gets the whole request timeout to answer.
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_millis(100);

/// Builds the client on its own thread: reqwest's blocking client panics
/// when built inside an async runtime. `None` if it cannot be built. If the
/// selected TLS has no crypto provider, a client that fails every request,
/// so the exporter doesn't build its own (which would panic) and batches
/// still spill.
pub(crate) fn client(timeout: Duration) -> Option<Box<dyn HttpClient>> {
    let build = move || tls::configure(builder(timeout)).map(|builder| builder.build().ok());
    match std::thread::spawn(build).join().ok()? {
        Ok(client) => Some(Box::new(client?)),
        Err(unavailable) => Some(Box::new(unavailable)),
    }
}

pub(super) fn builder(timeout: Duration) -> reqwest::blocking::ClientBuilder {
    reqwest::blocking::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT.min(timeout))
        .timeout(timeout)
}
