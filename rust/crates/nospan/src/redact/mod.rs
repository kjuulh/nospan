//! Raw argv redaction for [`crate::Capture::Redacted`] (design §2.3).
//!
//! `spec/redaction-vectors.json` (`argv`) holds the cases the Go library
//! passes too; its description states the rules in order.

mod entropy;
mod flag;

use std::collections::BTreeSet;

use flag::{Flag, redact_value};

use crate::scrub::REDACTED;

/// The argv rules, plus the short flags the CLI framework maps to
/// sensitive long names (`-p` for `--password`).
#[derive(Debug, Clone, Default)]
pub(crate) struct ArgRules {
    pub shorts: BTreeSet<char>,
}

impl ArgRules {
    /// Redacts a whole argv, element by element.
    pub fn redact<S: AsRef<str>>(&self, args: &[S]) -> Vec<String> {
        let mut hide_next = false;
        args.iter()
            .map(|arg| {
                if std::mem::take(&mut hide_next) {
                    return REDACTED.to_owned();
                }
                let (redacted, hides) = self.arg(arg.as_ref());
                hide_next = hides;
                redacted
            })
            .collect()
    }

    /// One argument, and whether the next one is its value.
    fn arg(&self, arg: &str) -> (String, bool) {
        let Some(flag) = Flag::parse(arg) else {
            return (redact_value(arg), false);
        };
        match self.first_short(&flag) {
            Some(i) => attached_short(arg, i),
            None => flag.redact(),
        }
    }

    /// The byte index in the argument of the first sensitive short in a
    /// single-dash group like `-vp` or `-phunter2`.
    fn first_short(&self, flag: &Flag) -> Option<usize> {
        if flag.dashes != "-" {
            return None;
        }
        flag.raw[1..]
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .position(|c| self.shorts.contains(&c))
            .map(|i| i + 1)
    }
}

/// Hides what follows the short at `i`: the rest of the argument, or the
/// next one.
fn attached_short(arg: &str, i: usize) -> (String, bool) {
    let (head, rest) = arg.split_at(i + 1);
    match rest {
        "" => (arg.to_owned(), true),
        _ if rest.starts_with('=') => (format!("{head}={REDACTED}"), false),
        _ => (format!("{head}{REDACTED}"), false),
    }
}

#[cfg(test)]
mod tests;
