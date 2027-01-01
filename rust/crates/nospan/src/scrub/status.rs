//! The status description recorded from `Telemetry::fail`.

use super::{echo::redact_echoed, home::replace_home, rules::scrub};

/// `message` without the argument values of `args` (see
/// [`redact_echoed`]), with `home` as `~`, then scrubbed.
pub(crate) fn status_message(
    args: &[String],
    path: &[String],
    allowed: &[String],
    home: Option<&str>,
    message: &str,
) -> String {
    let text = redact_echoed(args, path, allowed, message);
    let text = match home {
        Some(home) => replace_home(&text, home),
        None => text,
    };
    scrub(&text)
}
