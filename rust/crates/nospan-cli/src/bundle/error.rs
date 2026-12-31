//! Why a bundle could not be read.

use std::io;

use super::format::MAX_RECORD;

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
