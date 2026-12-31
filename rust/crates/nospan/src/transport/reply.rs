//! What a client hands back to the exporter.

use std::{future::Future, pin::Pin};

use opentelemetry_http::{Bytes, HttpError, Response};

pub(crate) type Reply = Result<Response<Bytes>, HttpError>;

/// What `#[async_trait]` expands `send_bytes` to; written out so the crate
/// needs no proc-macro dependency.
pub(crate) type BoxedReply<'a> = Pin<Box<dyn Future<Output = Reply> + Send + 'a>>;

/// A response with an empty body.
pub(crate) fn status(code: u16) -> Reply {
    Ok(Response::builder().status(code).body(Bytes::new())?)
}
