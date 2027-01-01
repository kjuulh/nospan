//! The network client every OTLP/HTTP exporter sends through: a blocking
//! reqwest client like the one `opentelemetry-otlp` builds when given none,
//! but with a short connect budget.

use std::time::Duration;

use opentelemetry_http::HttpClient;

/// DNS, TCP connect and TLS handshake together. A collector that can't be
/// reached within this costs the tool no more than this at exit; a
/// reachable one still gets the whole request timeout to answer.
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_millis(100);

/// Builds the client on its own thread: reqwest's blocking client panics
/// when built inside an async runtime. `None` if it cannot be built.
pub(crate) fn client(timeout: Duration) -> Option<Box<dyn HttpClient>> {
    let build = move || builder(timeout).build().ok();
    let client = std::thread::spawn(build).join().ok()??;
    Some(Box::new(client))
}

pub(super) fn builder(timeout: Duration) -> reqwest::blocking::ClientBuilder {
    reqwest::blocking::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT.min(timeout))
        .timeout(timeout)
}
