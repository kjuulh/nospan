//! Builds `TRACEPARENT` values (`00-<trace>-<span>-<flags>`).

use crate::ids::{self, IdError, SPAN_ID_LEN, TRACE_ID_LEN};

/// The parts of an incoming `TRACEPARENT` that a new value can reuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parent {
    pub trace_id: String,
    pub sampled: bool,
}

/// Parses a W3C `traceparent` header value. Returns `None` if it is invalid.
///
/// Version `00` must be exactly four fields. Later versions may append
/// fields after a `-`, as the W3C spec requires parsers to accept. Version
/// `ff` is invalid. The header is lowercase on the wire, so uppercase is
/// rejected.
pub fn parse_parent(value: &str) -> Option<Parent> {
    let value = value.trim();
    let (head, rest) = (value.get(..55)?, value.get(55..)?);
    let fields: Vec<&str> = head.split('-').collect();
    let [version, trace, span, flags] = fields[..] else {
        return None;
    };
    if !fields.iter().all(|f| is_lower_hex(f)) || !version_ok(version, rest) {
        return None;
    }
    let trace_id = ids::parse_hex_id(trace, TRACE_ID_LEN).ok()?;
    ids::parse_hex_id(span, SPAN_ID_LEN).ok()?;
    let sampled = sampled_flag(flags)?;
    Some(Parent { trace_id, sampled })
}

/// The sampled bit of a two-hex-digit flags field.
fn sampled_flag(flags: &str) -> Option<bool> {
    let flags = u8::from_str_radix(flags, 16)
        .ok()
        .filter(|_| flags.len() == 2)?;
    Some(flags & 1 == 1)
}

fn is_lower_hex(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Version `00` has nothing after the flags; later versions may continue
/// with `-<more>`; `ff` is forbidden.
fn version_ok(version: &str, rest: &str) -> bool {
    match version {
        "ff" => false,
        "00" => rest.is_empty(),
        v if v.len() == 2 => rest.is_empty() || rest.starts_with('-'),
        _ => false,
    }
}

/// What the caller asked for on the command line.
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// An explicit trace id (any case); validated and lowercased.
    pub trace_id: Option<String>,
    /// An explicit sampled flag.
    pub sampled: Option<bool>,
}

/// Builds a new `TRACEPARENT` with a fresh span id.
///
/// The trace id is the explicit one, else the incoming parent's, else a new
/// random one. The sampled flag is the explicit one, else the parent's
/// (only when its trace id is used), else sampled.
pub fn build(request: &Request, incoming: Option<&str>) -> Result<String, IdError> {
    let (trace_id, inherited) = match &request.trace_id {
        Some(id) => (ids::parse_hex_id(id, TRACE_ID_LEN)?, None),
        None => match incoming.and_then(parse_parent) {
            Some(parent) => (parent.trace_id, Some(parent.sampled)),
            None => (ids::random_hex_id(TRACE_ID_LEN), None),
        },
    };
    let sampled = request.sampled.or(inherited).unwrap_or(true);
    let span_id = ids::random_hex_id(SPAN_ID_LEN);
    Ok(format!("00-{trace_id}-{span_id}-0{}", u8::from(sampled)))
}
