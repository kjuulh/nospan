//! `nospan ship`: replays spool files to an OTLP/HTTP endpoint.

use std::{fs, io, path::Path};

use reqwest::blocking::Client;

use crate::{
    delivery::{self, Outcome},
    otlp::{self, Lookup, Target},
    spool::{self, Signal, SpoolFile},
};

/// What one `ship` run did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Delivered and deleted.
    pub shipped: usize,
    /// Left in place for a later run (retryable error, or not tried after one).
    pub kept: usize,
    /// Rejected and moved to `failed/`.
    pub failed: usize,
    /// Why the run stopped early, if it did.
    pub stopped: Option<String>,
}

impl Report {
    /// True when every file was delivered.
    pub fn is_complete(&self) -> bool {
        self.kept == 0 && self.failed == 0
    }
}

/// Why `ship` could not run at all.
#[derive(Debug)]
pub enum ShipError {
    /// A signal had files but no endpoint is configured for it.
    NoEndpoint(Signal),
    Io(io::Error),
    Client(reqwest::Error),
}

impl std::fmt::Display for ShipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoEndpoint(s) => write!(
                f,
                "no endpoint for {}: pass --endpoint or set OTEL_EXPORTER_OTLP_ENDPOINT",
                s.as_str()
            ),
            Self::Io(e) => write!(f, "spool: {e}"),
            Self::Client(_) => f.write_str("could not create the HTTP client"),
        }
    }
}

/// Ships every finished file in `dir`, oldest first per signal.
///
/// Stops at the first retryable error (429, 5xx, network) and keeps the
/// rest: the endpoint is unlikely to accept the next file either, and with
/// an unreachable endpoint each file would otherwise wait for the timeout.
pub fn ship(dir: &Path, endpoint: Option<&str>, env: Lookup) -> Result<Report, ShipError> {
    let files = spool::list(dir).map_err(ShipError::Io)?;
    let targets = targets(&files, endpoint, env)?;
    let client = delivery::client().map_err(ShipError::Client)?;
    let mut report = Report::default();
    for (index, file) in files.iter().enumerate() {
        let target = targets[file.signal as usize].as_ref();
        let target = target.expect("resolved for every listed signal");
        if let Some(reason) = deliver(dir, &client, target, file, &mut report)? {
            report.kept = files.len() - index;
            report.stopped = Some(reason);
            break;
        }
    }
    Ok(report)
}

/// Sends one file and applies the outcome. Returns the reason to stop on a
/// retryable error.
fn deliver(
    dir: &Path,
    client: &Client,
    target: &Target,
    file: &SpoolFile,
    report: &mut Report,
) -> Result<Option<String>, ShipError> {
    let body = fs::read(&file.path).map_err(ShipError::Io)?;
    match delivery::send(client, target, body) {
        Outcome::Delivered => {
            fs::remove_file(&file.path).map_err(ShipError::Io)?;
            report.shipped += 1;
        }
        Outcome::Rejected(_) => {
            spool::move_to_failed(dir, file).map_err(ShipError::Io)?;
            report.failed += 1;
        }
        Outcome::Retry(reason) => return Ok(Some(reason)),
    }
    Ok(None)
}

/// Resolves a target for each signal that has files, indexed by `Signal`.
fn targets(
    files: &[SpoolFile],
    endpoint: Option<&str>,
    env: Lookup,
) -> Result<[Option<Target>; 3], ShipError> {
    let mut targets = [None, None, None];
    for signal in Signal::ALL {
        if files.iter().any(|f| f.signal == signal) {
            let target =
                otlp::target(signal, endpoint, env).ok_or(ShipError::NoEndpoint(signal))?;
            targets[signal as usize] = Some(target);
        }
    }
    Ok(targets)
}
