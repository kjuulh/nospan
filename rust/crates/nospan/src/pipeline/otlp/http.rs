//! OTLP/HTTP protobuf, the default wire, and the only one the spool uses.

use std::time::Duration;

use opentelemetry_otlp::{Protocol, WithExportConfig, WithHttpConfig};

use crate::transport::Transport;

/// Protobuf to the URL through our client (see [`Transport::for_target`]).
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
            .with_timeout(self.timeout);
        match self.transport {
            Some(transport) => builder.with_http_client(transport),
            None => builder,
        }
    }
}
