//! TLS for the network client, chosen by the crate's `tls-*` features. A
//! process-wide rustls `CryptoProvider` the app installed always wins; then
//! ring (`tls-ring`), then aws-lc-rs (`tls-aws-lc`, inside reqwest). With
//! only `tls-no-provider`, a missing provider makes the client unusable.
//! With no TLS feature, reqwest has no TLS and `https://` requests fail.

use opentelemetry_http::{Bytes, HttpClient, Request};
use reqwest::blocking::ClientBuilder;

use crate::transport::reply::BoxedReply;

/// No TLS crypto provider: every request fails with this reason.
#[derive(Debug)]
pub(crate) struct Unavailable(pub String);

impl HttpClient for Unavailable {
    fn send_bytes<'life0, 'async_trait>(&'life0 self, _: Request<Bytes>) -> BoxedReply<'async_trait>
    where
        'life0: 'async_trait,
        Self: 'async_trait,
    {
        let reason = format!("TLS unavailable: {}", self.0);
        Box::pin(async move { Err(reason.into()) })
    }
}

/// ring, or the installed provider, with the platform verifier as
/// reqwest's own rustls setup uses; HTTP/1.1 only, as reqwest offers
/// without its `http2` feature.
#[cfg(feature = "tls-ring")]
pub(crate) fn configure(builder: ClientBuilder) -> Result<ClientBuilder, Unavailable> {
    use rustls_platform_verifier::BuilderVerifierExt;
    use std::sync::Arc;

    // Deprecated in rustls 0.23.48 only for lacking post-quantum key
    // exchange; ring is what `tls-ring` asks for.
    #[allow(deprecated)]
    let ring = rustls::crypto::ring::default_provider;
    let provider = rustls::crypto::CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(ring()));
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .and_then(|config| config.with_platform_verifier())
        .map_err(|error| Unavailable(error.to_string()))?;
    let mut config = config.with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(builder.tls_backend_preconfigured(config))
}

#[cfg(all(
    feature = "tls-no-provider",
    not(feature = "tls-ring"),
    not(feature = "tls-aws-lc")
))]
pub(crate) fn configure(builder: ClientBuilder) -> Result<ClientBuilder, Unavailable> {
    match rustls::crypto::CryptoProvider::get_default() {
        Some(_) => Ok(builder),
        None => Err(Unavailable("no rustls CryptoProvider installed".to_owned())),
    }
}

/// aws-lc-rs (or the installed provider) inside reqwest, or no TLS.
#[cfg(all(
    not(feature = "tls-ring"),
    any(feature = "tls-aws-lc", not(feature = "tls-no-provider"))
))]
pub(crate) fn configure(builder: ClientBuilder) -> Result<ClientBuilder, Unavailable> {
    Ok(builder)
}
