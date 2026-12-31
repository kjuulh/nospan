//! `nospan ship`: replays a spool directory or a bundle to an OTLP/HTTP
//! endpoint.

use std::{fs, path::Path};

use reqwest::blocking::Client;

mod bundle;
mod replay;
mod report;
mod targets;

pub use bundle::ship_bundle;
pub use report::{Report, ShipError};

use crate::{
    delivery::{self, Outcome},
    otlp::{Lookup, Target},
    spool::{self, SpoolFile},
};
use targets::Targets;

/// Ships every finished file in `dir`, oldest first per signal.
///
/// Stops at the first retryable error (429, 5xx, network) and keeps the
/// rest: the endpoint is unlikely to accept the next file either, and with
/// an unreachable endpoint each file would otherwise wait for the timeout.
pub fn ship(dir: &Path, endpoint: Option<&str>, env: Lookup) -> Result<Report, ShipError> {
    let files = spool::list(dir).map_err(ShipError::Io)?;
    let targets = Targets::resolve(files.iter().map(|f| f.signal), endpoint, env)?;
    let client = delivery::client().map_err(ShipError::Client)?;
    let mut report = Report::default();
    for (index, file) in files.iter().enumerate() {
        let target = targets.get(file.signal);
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

/// Ships `input`: a regular file is a bundle, anything else a spool
/// directory. `failed_out` is only valid for a bundle.
pub fn ship_path(
    input: &Path,
    endpoint: Option<&str>,
    env: Lookup,
    failed_out: Option<&Path>,
) -> Result<Report, ShipError> {
    if input.is_file() {
        ship_bundle(input, endpoint, env, failed_out)
    } else if failed_out.is_some() {
        Err(ShipError::Usage("--failed-out is only for bundle input"))
    } else {
        ship(input, endpoint, env)
    }
}
