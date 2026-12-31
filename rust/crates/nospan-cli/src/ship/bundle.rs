//! Replays a bundle file. The bundle itself is never modified; records that
//! were not delivered can be written to a new bundle (`--failed-out`).

use std::{
    fs::{self, File},
    io::{self, BufReader},
    path::Path,
};

use super::{
    replay::{Sink, replay},
    report::{Report, ShipError},
    targets::Targets,
};
use crate::{
    atomic,
    bundle::{Reader, format},
    delivery,
    otlp::Lookup,
    spool::Signal,
};

/// Ships every record in the bundle at `path`, in file order.
///
/// The whole file is validated first, so a malformed bundle sends nothing.
/// Like a spool run, it stops at the first retryable error; that record and
/// the rest count as kept. With `failed_out`, every undelivered record
/// (rejected, retryable or not tried) goes to a new bundle there, written
/// atomically even when it ends up empty.
pub fn ship_bundle(
    path: &Path,
    endpoint: Option<&str>,
    env: Lookup,
    failed_out: Option<&Path>,
) -> Result<Report, ShipError> {
    if let Some(out) = failed_out {
        refuse_same_file(path, out)?;
    }
    let present = scan(path)?;
    let targets = Targets::resolve(present, endpoint, env)?;
    let client = delivery::client().map_err(ShipError::Client)?;
    let replay = |sink: Sink| replay(path, &client, &targets, sink);
    with_failed_out(failed_out, replay).map_err(ShipError::Io)
}

/// Runs `replay` with a sink that writes undelivered records to a new
/// bundle at `failed_out`, or drops them.
fn with_failed_out(
    failed_out: Option<&Path>,
    replay: impl FnOnce(Sink) -> io::Result<Report>,
) -> io::Result<Report> {
    let Some(out) = failed_out else {
        return replay(&mut |_| Ok(()));
    };
    atomic::write_atomic(out, |w| {
        format::write_magic(w)?;
        replay(&mut |r| format::write_record(w, r.signal, &r.body))
    })
}

/// Validates the bundle and returns the signals it holds.
fn scan(path: &Path) -> Result<Vec<Signal>, ShipError> {
    let file = File::open(path).map_err(ShipError::Io)?;
    let reader = Reader::new(BufReader::new(file)).map_err(ShipError::Format)?;
    let mut present = Vec::new();
    for record in reader {
        let signal = record.map_err(ShipError::Format)?.signal;
        if !present.contains(&signal) {
            present.push(signal);
        }
    }
    Ok(present)
}

/// `--failed-out` must not replace the bundle being read.
fn refuse_same_file(input: &Path, out: &Path) -> Result<(), ShipError> {
    let same = match (fs::canonicalize(input), fs::canonicalize(out)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if same {
        return Err(ShipError::Usage(
            "--failed-out must not be the input bundle",
        ));
    }
    Ok(())
}
