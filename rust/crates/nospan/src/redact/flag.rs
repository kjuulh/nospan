//! One argument of the form `-name`, `--name`, `-name=value` or
//! `--name=value`, and the value rules every other argument gets.

use std::sync::LazyLock;

use regex::Regex;

use super::entropy::redact_high_entropy;
use crate::{names::is_sensitive_name, scrub};

/// A plain flag name, and the name in a `NAME=value` assignment.
const NAMES: [&str; 2] = [
    r"^[A-Za-z0-9][A-Za-z0-9_.\-]*$",
    r"^[A-Za-z_][A-Za-z0-9_.\-]*$",
];

static COMPILED: LazyLock<[Regex; 2]> =
    LazyLock::new(|| NAMES.map(|p| Regex::new(p).expect("valid rule")));

pub(super) const REDACTED: &str = "REDACTED";

pub(super) struct Flag<'a> {
    pub raw: &'a str,
    pub dashes: &'static str,
    name: &'a str,
    value: Option<&'a str>,
}

impl<'a> Flag<'a> {
    /// `None` unless `arg` starts with one or two dashes and a plain name.
    pub fn parse(arg: &'a str) -> Option<Self> {
        let (body, dashes) = split_dashes(arg)?;
        let (name, value) = body
            .split_once('=')
            .map_or((body, None), |(name, value)| (name, Some(value)));
        COMPILED[0].is_match(name).then_some(Self {
            raw: arg,
            dashes,
            name,
            value,
        })
    }

    /// A sensitive name loses the value after `=`, or hides the next
    /// argument. Other flags keep their name; their value is a value.
    /// Returns the argument and whether the next one is hidden.
    pub fn redact(&self) -> (String, bool) {
        let dashes = self.dashes;
        let name = self.name;
        match self.value {
            Some(_) if is_sensitive_name(name) => (format!("{dashes}{name}={REDACTED}"), false),
            None if is_sensitive_name(name) => (self.raw.to_owned(), true),
            Some(value) => (format!("{dashes}{name}={}", redact_value(value)), false),
            None => (redact_value(self.raw), false),
        }
    }
}

/// The text after one or two leading dashes, and those dashes.
fn split_dashes(arg: &str) -> Option<(&str, &'static str)> {
    let body = arg.strip_prefix('-')?;
    Some(
        body.strip_prefix('-')
            .map_or((body, "-"), |rest| (rest, "--")),
    )
}

/// A sensitive `NAME=value` loses its value; anything else goes through
/// the value scrubber, then the entropy heuristic.
pub(super) fn redact_value(value: &str) -> String {
    if let Some((name, _)) = value.split_once('=') {
        if COMPILED[1].is_match(name) && is_sensitive_name(name) {
            return format!("{name}={REDACTED}");
        }
    }
    redact_high_entropy(&scrub(value))
}
