//! `${VAR}` templates from `spec/cicd.md`.

use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::settings::{Lookup, get};

static VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{([A-Za-z0-9_]+)\}").unwrap());

/// `template` with every `${VAR}` replaced, or `None` if any is unset or
/// empty.
pub(super) fn expand(template: &str, env: Lookup) -> Option<String> {
    let mut complete = true;
    let value = VAR.replace_all(template, |caps: &Captures| {
        let value = get(env, &caps[1]);
        complete &= value.is_some();
        value.unwrap_or_default()
    });
    complete.then(|| value.into_owned())
}
