//! This process's command-line values, echoed back in an error message.
//! Rules: the `echoed_args` section of `spec/redaction-vectors.json`.

use super::bounded::replace_bounded;

/// Shorter values are kept: they'd mangle messages (`-n 42`, `--env dev`)
/// and say little.
const MIN_CHARS: usize = 4;

/// Replaces every value in `args` (the argv, executable first) found in
/// `message` with `REDACTED`, except command path words (`path`) and
/// recorded allowlisted values (`allowed`).
pub(crate) fn redact_echoed(
    args: &[String],
    path: &[String],
    allowed: &[String],
    message: &str,
) -> String {
    let mut values: Vec<&str> = args
        .iter()
        .skip(1)
        .filter_map(|arg| value_of(arg))
        .filter(|v| v.chars().count() >= MIN_CHARS)
        .filter(|v| !path.iter().chain(allowed).any(|known| known == v))
        .collect();
    values.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    values.dedup();
    values.iter().fold(message.to_owned(), |text, value| {
        replace_bounded(&text, value, super::rules::REDACTED, |b| {
            b.is_ascii_alphanumeric()
        })
    })
}

/// A positional argument whole, or what follows `=` in a flag.
fn value_of(arg: &str) -> Option<&str> {
    if arg.starts_with('-') {
        arg.split_once('=').map(|(_, value)| value)
    } else {
        Some(arg)
    }
}
