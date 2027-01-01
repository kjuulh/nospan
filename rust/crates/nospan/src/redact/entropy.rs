//! The long high-entropy token heuristic (design §2.3), used only at
//! [`crate::Capture::Redacted`]. Same thresholds as Go (§10, §14).

use std::sync::LazyLock;

use regex::Regex;

use crate::scrub::REDACTED;

/// Bits per byte at or above which a run counts as a secret. Random hex of
/// 32+ characters measures above 3.1 and random base64 above 4.1.
const HEX_BITS: f64 = 3.0;
const BASE64_BITS: f64 = 4.0;

/// Hex runs, then base64 / base64url runs, each 32+ characters.
const RUNS: [&str; 2] = [r"[0-9A-Fa-f]{32,}", r"[A-Za-z0-9+/_\-]{32,}"];

static COMPILED: LazyLock<[Regex; 2]> =
    LazyLock::new(|| RUNS.map(|p| Regex::new(p).expect("valid rule")));

/// Replaces long random-looking runs with `REDACTED`: hex runs first, then
/// base64 runs that mix upper case, lower case and digits.
pub(super) fn redact_high_entropy(text: &str) -> String {
    let [hex, base64] = &*COMPILED;
    let text = replace_if(hex, text, |run| shannon(run) >= HEX_BITS);
    replace_if(base64, &text, |run| {
        mixed_classes(run) && shannon(run) >= BASE64_BITS
    })
}

fn replace_if(re: &Regex, text: &str, secret: impl Fn(&str) -> bool) -> String {
    re.replace_all(text, |caps: &regex::Captures| {
        let run = &caps[0];
        if secret(run) { REDACTED } else { run }.to_owned()
    })
    .into_owned()
}

fn mixed_classes(run: &str) -> bool {
    let has = |f: fn(&u8) -> bool| run.as_bytes().iter().any(f);
    has(u8::is_ascii_uppercase) && has(u8::is_ascii_lowercase) && has(u8::is_ascii_digit)
}

/// Shannon entropy in bits per byte.
pub(super) fn shannon(text: &str) -> f64 {
    let mut counts = [0usize; 256];
    for &b in text.as_bytes() {
        counts[usize::from(b)] += 1;
    }
    let len = text.len() as f64;
    let term = |n: usize| (n as f64 / len) * (len / n as f64).log2();
    counts.iter().filter(|&&n| n > 0).map(|&n| term(n)).sum()
}
