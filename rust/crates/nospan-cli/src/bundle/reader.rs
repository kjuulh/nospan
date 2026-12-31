//! Streams records out of a bundle, checking each header before reading
//! its body.

use std::io::{self, Read};

use super::{
    error::FormatError,
    format::{MAGIC, MAX_RECORD, Record},
};
use crate::spool::Signal;

/// Reads records one at a time; see [`Reader::new`].
pub struct Reader<R> {
    inner: R,
    offset: u64,
}

impl<R: Read> Reader<R> {
    /// Checks the magic and positions at the first record.
    pub fn new(mut inner: R) -> Result<Self, FormatError> {
        let mut magic = [0u8; 8];
        let n = read_full(&mut inner, &mut magic)?;
        if n < MAGIC.len() || &magic != MAGIC {
            return Err(FormatError::BadMagic);
        }
        Ok(Self { inner, offset: 8 })
    }

    /// The next record, or `None` at a clean end of file.
    pub fn next_record(&mut self) -> Result<Option<Record>, FormatError> {
        let Some((signal, len)) = self.read_header()? else {
            return Ok(None);
        };
        let mut body = Vec::new();
        let read = (&mut self.inner).take(len).read_to_end(&mut body);
        self.offset += read.map_err(FormatError::Io)? as u64;
        if (body.len() as u64) < len {
            return Err(FormatError::Truncated {
                offset: self.offset,
            });
        }
        Ok(Some(Record { signal, body }))
    }

    /// Reads and checks a record header: its signal and body length.
    fn read_header(&mut self) -> Result<Option<(Signal, u64)>, FormatError> {
        let offset = self.offset;
        let mut header = [0u8; 5];
        match read_full(&mut self.inner, &mut header)? {
            0 => return Ok(None),
            5 => self.offset += 5,
            n => {
                return Err(FormatError::Truncated {
                    offset: offset + n as u64,
                });
            }
        }
        decode_header(header, offset).map(Some)
    }
}

impl<R: Read> Iterator for Reader<R> {
    type Item = Result<Record, FormatError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_record().transpose()
    }
}

/// Reads until `buf` is full or end of file; returns the bytes read.
fn read_full(inner: &mut impl Read, buf: &mut [u8]) -> Result<usize, FormatError> {
    let mut filled = 0;
    while filled < buf.len() {
        match inner.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(FormatError::Io(e)),
        }
    }
    Ok(filled)
}

/// The signal and body length of a record header at `offset`.
fn decode_header(header: [u8; 5], offset: u64) -> Result<(Signal, u64), FormatError> {
    let code = header[0];
    let signal = Signal::from_code(code).ok_or(FormatError::UnknownSignal { code, offset })?;
    let len = u64::from(u32::from_be_bytes([
        header[1], header[2], header[3], header[4],
    ]));
    if len > MAX_RECORD as u64 {
        return Err(FormatError::TooLarge { len, offset });
    }
    Ok((signal, len))
}
