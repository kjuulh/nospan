//! Sends a bundle's records in order and hands undelivered ones to a sink.

use std::{
    fs::File,
    io::{self, BufReader},
    path::Path,
};

use reqwest::blocking::Client;

use super::{report::Report, targets::Targets};
use crate::{
    bundle::{FormatError, Reader, format::Record},
    delivery::{self, Outcome},
};

/// Receives each record that was not delivered.
pub(super) type Sink<'a> = &'a mut dyn FnMut(&Record) -> io::Result<()>;

/// Sends every record at `path`; stops sending at the first retryable error.
pub(super) fn replay(
    path: &Path,
    client: &Client,
    targets: &Targets,
    sink: Sink,
) -> io::Result<Report> {
    let reader = Reader::new(BufReader::new(File::open(path)?)).map_err(invalid)?;
    let mut report = Report::default();
    for record in reader {
        let record = record.map_err(invalid)?;
        if !deliver(client, targets, &record, &mut report) {
            sink(&record)?;
        }
    }
    Ok(report)
}

/// Sends one record unless the run has stopped; returns whether it was
/// delivered.
fn deliver(client: &Client, targets: &Targets, record: &Record, report: &mut Report) -> bool {
    if report.stopped.is_some() {
        report.kept += 1;
        return false;
    }
    match delivery::send(client, targets.get(record.signal), record.body.clone()) {
        Outcome::Delivered => {
            report.shipped += 1;
            return true;
        }
        Outcome::Rejected(_) => report.failed += 1,
        Outcome::Retry(reason) => {
            report.kept += 1;
            report.stopped = Some(reason);
        }
    }
    false
}

fn invalid(error: FormatError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
