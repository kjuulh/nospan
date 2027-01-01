//! OTLP/HTTP protobuf, the default wire, and the only one the spool uses.

use std::time::Duration;

use opentelemetry_otlp::{Protocol, RetryPolicy, WithExportConfig, WithHttpConfig};

use crate::transport::Transport;

/// Protobuf to the URL through our client (see [`Transport::for_target`]).
/// One attempt, no retries: a CLI exits right after it, and batches that
/// fail are kept by spilling to the spool, not by retrying.
pub(crate) struct HttpWire {
    pub endpoint: String,
    pub timeout: Duration,
    pub transport: Option<Transport>,
}

impl HttpWire {
    pub fn configure<B: WithExportConfig + WithHttpConfig>(self, builder: B) -> B {
        let builder = builder
            .with_protocol(Protocol::HttpBinary)
            .with_endpoint(self.endpoint)
            .with_timeout(self.timeout)
            .with_retry_policy(RetryPolicy::disabled());
        match self.transport {
            Some(transport) => builder.with_http_client(transport),
            None => builder,
        }
    }
}
