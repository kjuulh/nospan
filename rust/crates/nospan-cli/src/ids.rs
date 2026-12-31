//! W3C trace and span ids: validation and random generation.

use std::{
    collections::hash_map::RandomState,
    fs::File,
    hash::{BuildHasher, Hasher},
    io::Read,
};

/// Length of a trace id in hex characters.
pub const TRACE_ID_LEN: usize = 32;
/// Length of a span (parent) id in hex characters.
pub const SPAN_ID_LEN: usize = 16;

/// Why an id was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdError {
    /// Not exactly the expected number of characters.
    Length { expected: usize, actual: usize },
    /// Contains a character outside `[0-9a-fA-F]`.
    NotHex,
    /// All zeros, which W3C trace context defines as invalid.
    AllZero,
}

impl std::fmt::Display for IdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Length { expected, actual } => {
                write!(f, "expected {expected} hex characters, got {actual}")
            }
            Self::NotHex => f.write_str("contains a non-hex character"),
            Self::AllZero => f.write_str("must not be all zeros"),
        }
    }
}

/// Checks that `id` has `len` hex characters and is not all zero, and
/// returns it lowercased.
pub fn parse_hex_id(id: &str, len: usize) -> Result<String, IdError> {
    if id.len() != len {
        return Err(IdError::Length {
            expected: len,
            actual: id.chars().count(),
        });
    }
    if !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(IdError::NotHex);
    }
    if id.bytes().all(|b| b == b'0') {
        return Err(IdError::AllZero);
    }
    Ok(id.to_ascii_lowercase())
}

/// A random, non-zero id of `len` hex characters (`len` must be even).
pub fn random_hex_id(len: usize) -> String {
    loop {
        let mut bytes = vec![0u8; len / 2];
        fill_random(&mut bytes);
        if bytes.iter().any(|b| *b != 0) {
            return bytes.iter().map(|b| format!("{b:02x}")).collect();
        }
    }
}

/// Fills `buf` from the OS: `/dev/urandom` where it exists, otherwise std's
/// per-process OS-seeded hasher keys.
fn fill_random(buf: &mut [u8]) {
    let urandom = File::open("/dev/urandom").and_then(|mut f| f.read_exact(buf));
    if urandom.is_err() {
        fill_from_hasher(buf);
    }
}

fn fill_from_hasher(buf: &mut [u8]) {
    for chunk in buf.chunks_mut(8) {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_usize(chunk.as_ptr() as usize);
        let word = hasher.finish().to_le_bytes();
        chunk.copy_from_slice(&word[..chunk.len()]);
    }
}
