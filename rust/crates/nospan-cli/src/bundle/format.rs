//! The bundle file format (`spec/spool.md`): the magic `NOSPANB1`, then
//! records of `[u8 signal][u32 big-endian length][body]`.

use std::io::{self, Write};

use crate::spool::Signal;

/// The first eight bytes of every bundle.
pub const MAGIC: &[u8; 8] = b"NOSPANB1";
/// The largest body one record may hold (64 MiB).
pub const MAX_RECORD: usize = 64 * 1024 * 1024;

/// One OTLP/HTTP protobuf request body and its signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub signal: Signal,
    pub body: Vec<u8>,
}

/// Writes the bundle header.
pub fn write_magic(out: &mut impl Write) -> io::Result<()> {
    out.write_all(MAGIC)
}

/// Writes one record. Bodies over [`MAX_RECORD`] are refused.
pub fn write_record(out: &mut impl Write, signal: Signal, body: &[u8]) -> io::Result<()> {
    let len = u32::try_from(body.len())
        .ok()
        .filter(|_| body.len() <= MAX_RECORD)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "record over 64 MiB"))?;
    out.write_all(&[signal.code()])?;
    out.write_all(&len.to_be_bytes())?;
    out.write_all(body)
}
