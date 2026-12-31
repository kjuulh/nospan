//! The bundle file format (`spec/spool.md`): the magic `NOSPANB1`, then
//! records of `[u8 signal][u32 big-endian length][body]`.

use std::io::{self, Read, Write};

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

/// Why a bundle could not be read. Offsets are bytes from the file start.
#[derive(Debug)]
pub enum FormatError {
    BadMagic,
    Truncated { offset: u64 },
    UnknownSignal { code: u8, offset: u64 },
    TooLarge { len: u64, offset: u64 },
    Io(io::Error),
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadMagic => f.write_str("not a nospan bundle (missing NOSPANB1 header)"),
            Self::Truncated { offset } => write!(f, "bundle is truncated at byte {offset}"),
            Self::UnknownSignal { code, offset } => {
                write!(f, "unknown record signal {code} at byte {offset}")
            }
            Self::TooLarge { len, offset } => write!(
                f,
                "record at byte {offset} is {len} bytes, over the {MAX_RECORD}-byte cap"
            ),
            Self::Io(e) => write!(f, "reading bundle: {e}"),
        }
    }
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
        let code = header[0];
        let signal = Signal::from_code(code).ok_or(FormatError::UnknownSignal { code, offset })?;
        let len = u64::from(u32::from_be_bytes([
            header[1], header[2], header[3], header[4],
        ]));
        if len > MAX_RECORD as u64 {
            return Err(FormatError::TooLarge { len, offset });
        }
        Ok(Some((signal, len)))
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
