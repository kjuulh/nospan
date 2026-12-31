//! The sensitive-name rules (design §2.3): flag names, log attribute keys
//! and env keys whose values must never be recorded.
//!
//! `spec/redaction-vectors.json` (`sensitive_names`) holds the cases the Go
//! library must agree on.

use std::sync::LazyLock;

use regex::Regex;

/// Matched anywhere in the normalized name (lowercase, leading dashes
/// dropped, `-` and `.` turned into `_`). Broad on purpose: a false
/// positive only hides a value.
const ANYWHERE: &str = r"pass|pwd|secret|token|api_?key|auth|credential|cookie|session|private|bearer|dsn|conn(ection)?_?str|cert(ificate)?_?key|signature";
/// Short words that would match too much inside other words: `sig` as a
/// whole `_`-separated segment, `key` as the whole name or its end.
const ANCHORED: &str = r"(^|_)sig(_|$)|key$";

static RULES: LazyLock<[Regex; 2]> =
    LazyLock::new(|| [ANYWHERE, ANCHORED].map(|p| Regex::new(p).expect("valid rule")));

/// Whether a value under this name must not be recorded.
pub fn is_sensitive_name(name: &str) -> bool {
    let normalized = normalize(name);
    RULES.iter().any(|rule| rule.is_match(&normalized))
}

/// `--Api-Key` and `api.key` both become `api_key`.
pub(crate) fn normalize(name: &str) -> String {
    name.trim_start_matches('-')
        .to_lowercase()
        .replace(['-', '.'], "_")
}
