//! The bundle codec. Everything codec-specific lives here, so swapping zstd
//! for another codec touches only this module.
//!
//! Pending operator approval of the `zstd` crate; until then `encoder`
//! returns `Unsupported`.

use std::io::{self, Write};

/// File extension of a bundle written with this codec.
pub const EXTENSION: &str = "tar.zst";

/// Wraps `out` in a compressing writer. Call `finish` on the result.
pub fn encoder<W: Write>(out: W) -> io::Result<Encoder<W>> {
    let _ = out;
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "bundle compression (zstd) is not available yet",
    ))
}

/// A compressing writer.
pub struct Encoder<W: Write> {
    inner: W,
}

impl<W: Write> Encoder<W> {
    /// Flushes the codec trailer and returns the inner writer.
    pub fn finish(self) -> io::Result<W> {
        Ok(self.inner)
    }
}

impl<W: Write> Write for Encoder<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
