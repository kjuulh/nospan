//! The result of a `ship` run and why one could not start.

use std::io;

use crate::{bundle::FormatError, spool::Signal};

/// What one `ship` run did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Delivered (and, for a spool, deleted).
    pub shipped: usize,
    /// Not delivered because of a retryable error, or not tried after one.
    pub kept: usize,
    /// Rejected by the endpoint (a spool moves these to `failed/`).
    pub failed: usize,
    /// Why the run stopped early, if it did.
    pub stopped: Option<String>,
}

impl Report {
    /// True when everything was delivered.
    pub fn is_complete(&self) -> bool {
        self.kept == 0 && self.failed == 0
    }

    /// `Ok` when complete, else why not, for the error message.
    pub fn outcome(&self) -> Result<(), String> {
        match (&self.stopped, self.is_complete()) {
            (_, true) => Ok(()),
            (Some(reason), _) => Err(format!("stopped on a retryable error: {reason}")),
            (None, _) => Err(format!("{} rejected by the endpoint", self.failed)),
        }
    }
}

/// Why `ship` could not run at all.
#[derive(Debug)]
pub enum ShipError {
    /// A signal had data but no endpoint is configured for it.
    NoEndpoint(Signal),
    /// The bundle is malformed; nothing was sent.
    Format(FormatError),
    /// `--failed-out` names the input bundle, or is given for a spool.
    Usage(&'static str),
    Io(io::Error),
    Client(reqwest::Error),
}

impl ShipError {
    /// 2 for bad input or configuration, else 1.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::NoEndpoint(_) | Self::Format(_) | Self::Usage(_) => 2,
            Self::Io(_) | Self::Client(_) => 1,
        }
    }
}

impl std::fmt::Display for ShipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoEndpoint(s) => write!(
                f,
                "no endpoint for {}: pass --endpoint or set OTEL_EXPORTER_OTLP_ENDPOINT",
                s.as_str()
            ),
            Self::Format(e) => e.fmt(f),
            Self::Usage(message) => f.write_str(message),
            Self::Io(e) => write!(f, "{e}"),
            Self::Client(_) => f.write_str("could not create the HTTP client"),
        }
    }
}
