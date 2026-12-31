//! POSTs one OTLP request body and classifies the response.

use reqwest::blocking::Client;

use crate::otlp::Target;

/// What to do with a spool file after one delivery attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// 2xx: the endpoint has the data; delete the file.
    Delivered,
    /// 429, 5xx or a network error: keep the file for a later run.
    Retry(String),
    /// Any other 4xx: the endpoint will never accept it; move to `failed/`.
    Rejected(String),
}

/// Classifies an HTTP status code per design §3.3(b).
pub fn classify(status: u16) -> Outcome {
    match status {
        200..=299 => Outcome::Delivered,
        400..=428 | 430..=499 => Outcome::Rejected(format!("HTTP {status}")),
        // 429, 5xx, and anything unexpected (1xx, an unfollowed 3xx) says
        // nothing bad about the file itself, so keep it.
        _ => Outcome::Retry(format!("HTTP {status}")),
    }
}

/// An HTTP client for shipping. Redirects are not followed, so headers
/// (which may carry credentials) only go to the configured endpoint.
pub fn client() -> reqwest::Result<Client> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
}

/// Sends `body` as an OTLP/HTTP protobuf request.
pub fn send(client: &Client, target: &Target, body: Vec<u8>) -> Outcome {
    let mut request = client
        .post(&target.url)
        .timeout(target.timeout)
        .header("Content-Type", "application/x-protobuf")
        .body(body);
    for (key, value) in &target.headers {
        request = request.header(key, value);
    }
    match request.send() {
        Ok(response) => classify(response.status().as_u16()),
        Err(error) => Outcome::Retry(network_reason(&error)),
    }
}

/// A short reason without the URL, which could hold credentials.
fn network_reason(error: &reqwest::Error) -> String {
    let kind = if error.is_timeout() {
        "timeout"
    } else if error.is_connect() {
        "connection failed"
    } else if error.is_builder() {
        "invalid request"
    } else {
        "network error"
    };
    kind.to_owned()
}
