//! The network client the spill wrapper sends through: the same blocking
//! reqwest client `opentelemetry-otlp` builds when given none.

use std::time::Duration;

use opentelemetry_http::HttpClient;

/// Builds the client on its own thread: reqwest's blocking client panics
/// when built inside an async runtime. `None` if it cannot be built.
pub(crate) fn client(timeout: Duration) -> Option<Box<dyn HttpClient>> {
    let build = move || {
        reqwest::blocking::Client::builder()
            .timeout(timeout)
            .build()
            .ok()
    };
    let client = std::thread::spawn(build).join().ok()??;
    Some(Box::new(client))
}
