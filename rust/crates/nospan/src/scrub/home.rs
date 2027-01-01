//! The process's home directory in a status message becomes `~`.
//! Rules: the `home_dir` section of `spec/redaction-vectors.json`.

use super::bounded::replace_bounded;

/// Replaces `home` with `~` where it isn't part of a longer path segment.
/// Ignored unless absolute and longer than `/`.
pub(crate) fn replace_home(message: &str, home: &str) -> String {
    let home = home.trim_end_matches('/');
    if !home.starts_with('/') {
        return message.to_owned();
    }
    replace_bounded(message, home, "~", |b| {
        b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')
    })
}

/// A filesystem path as nospan records it: this process's home directory
/// as `~`, then scrubbed, so no user name is left in it.
pub(crate) fn local_path(path: &str) -> String {
    local_path_in(path, &std::env::var("HOME").unwrap_or_default())
}

pub(super) fn local_path_in(path: &str, home: &str) -> String {
    super::rules::scrub(&replace_home(path, home))
}
