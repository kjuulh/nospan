//! OTLP/gRPC for direct export (feature `grpc`), and the tokio runtime
//! tonic's channels run on. Built only
//! when a signal exports over gRPC, so zero-config and HTTP-only stay free
//! of it.

use std::time::Duration;

use opentelemetry_otlp::{Protocol, RetryPolicy, WithExportConfig, WithTonicConfig};
use tokio::runtime::{Builder, EnterGuard, Handle};

/// A current-thread runtime driven by one parked helper thread. Exporters
/// are built inside it, so their channel tasks live there; the SDK's batch
/// threads then export through those channels from outside any runtime.
#[derive(Clone)]
pub(crate) struct Runtime {
    handle: Handle,
}

impl Runtime {
    /// `None` if the runtime or its thread cannot be started.
    pub fn start() -> Option<Self> {
        let runtime = Builder::new_current_thread().enable_all().build().ok()?;
        let handle = runtime.handle().clone();
        std::thread::Builder::new()
            .name("nospan-grpc".to_owned())
            .spawn(move || runtime.block_on(std::future::pending::<()>()))
            .ok()?;
        Some(Self { handle })
    }

    /// Makes this runtime current while an exporter is built.
    pub fn enter(&self) -> EnterGuard<'_> {
        self.handle.enter()
    }
}

/// gRPC to the endpoint as given. Headers, TLS and compression come from
/// the standard env, read by the exporter. No spill: there is no HTTP body.
/// One attempt, as over HTTP. The exporter builds its own lazy channel, so
/// there is no separate connect budget: an unreachable endpoint costs up to
/// the request timeout.
pub(crate) struct GrpcWire {
    pub endpoint: String,
    pub timeout: Duration,
    pub runtime: Runtime,
}

impl GrpcWire {
    pub fn configure<B: WithExportConfig + WithTonicConfig>(&self, builder: B) -> B {
        builder
            .with_protocol(Protocol::Grpc)
            .with_endpoint(self.endpoint.clone())
            .with_timeout(self.timeout)
            .with_retry_policy(RetryPolicy::disabled())
    }
}

/// Whether tonic can build a TLS channel to `endpoint` without panicking:
/// plain `http`, a bundled provider (`tls-ring`, `tls-aws-lc`), or a rustls
/// provider the app installed. Otherwise the signal is dropped.
pub(crate) fn tls_usable(endpoint: &str) -> bool {
    !endpoint.starts_with("https:")
        || cfg!(any(feature = "tls-ring", feature = "tls-aws-lc"))
        || installed()
}

#[cfg(feature = "tls-no-provider")]
fn installed() -> bool {
    rustls::crypto::CryptoProvider::get_default().is_some()
}

#[cfg(not(feature = "tls-no-provider"))]
fn installed() -> bool {
    false
}
