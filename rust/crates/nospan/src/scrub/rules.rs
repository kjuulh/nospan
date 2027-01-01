//! The scrub rules: credentials, token shapes and user names in free text.

use std::sync::LazyLock;

use regex::Regex;

/// What a removed value is replaced with, everywhere nospan redacts.
pub(crate) const REDACTED: &str = "REDACTED";

/// The name part of a `name=value` assignment with a sensitive name.
macro_rules! sensitive_key {
    () => {
        r"[A-Za-z0-9_\-]*?(?:PASSWORD|PASSWD|PASSPHRASE|SECRET|TOKEN|API[_\-]?KEY|PRIVATE[_\-]?KEY|CREDENTIALS?)[A-Za-z0-9_\-]*"
    };
}

const PEM: &str = r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----";
const AUTH_SCHEME: &str = r"(?i)\b(Bearer|Basic)\s+[A-Za-z0-9._~+/=\-]+";
const URL_USERINFO: &str = r"(?i)\b([a-z][a-z0-9+.\-]*://)[^/\s:@]+(?::[^/\s@]*)?@";
const QUERY_KEY: &str = r"(?i)([?&](?:X-Amz-Signature|X-Amz-Credential|X-Amz-Security-Token|AWSAccessKeyId|Signature|sig|X-Goog-Signature|token|access_token|api_key|apikey|key|password|secret|code)=)[^&#\s]*";
/// A key that starts a path segment (`/tmp/x-secret: …`) only counts before
/// `=`, since `path: error` is how tools report file errors.
const ASSIGNMENT: &str = concat!(
    r"(?i)((?:(?:^|[^A-Za-z0-9_\-/\\])",
    sensitive_key!(),
    r#"\s*["']?\s*[=:]|[/\\]"#,
    sensitive_key!(),
    r#"\s*["']?\s*=)\s*)(?:"[^"]*"|'[^']*'|[^\s&"']+)"#
);
const TOKEN_SHAPE: &str = r"\b(?:(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|glpat-[A-Za-z0-9_\-]{20,}|xox[abprs]-[A-Za-z0-9\-]{10,}|sk-[A-Za-z0-9_\-]{20,}|(?:AKIA|ASIA)[A-Z0-9]{16}|eyJ[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+)";
/// Other users' home directories; the process's own becomes `~` in status
/// messages ([`status_message`]).
const HOME_USER: &str = r#"(^|[^A-Za-z0-9._\-])(/(?:home|Users)/)[^/\s:"',;()\[\]<>{}]+"#;

/// Rules in the order they apply, with their replacements.
const RULES: [(&str, &str); 7] = [
    (PEM, "REDACTED"),
    (AUTH_SCHEME, "${1} REDACTED"),
    (URL_USERINFO, "${1}REDACTED:REDACTED@"),
    (QUERY_KEY, "${1}REDACTED"),
    (ASSIGNMENT, "${1}REDACTED"),
    (TOKEN_SHAPE, "REDACTED"),
    (HOME_USER, "${1}${2}USER"),
];

static COMPILED: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    RULES
        .iter()
        .map(|(pattern, replacement)| (Regex::new(pattern).expect("valid rule"), *replacement))
        .collect()
});

/// Replaces credentials in URLs, sensitive query values, `name=value`
/// assignments with sensitive names, auth headers and well-known token shapes
/// with `REDACTED`, and the user name in `/home/<name>` and `/Users/<name>`
/// with `USER`.
pub fn scrub(text: &str) -> String {
    COMPILED
        .iter()
        .fold(text.to_owned(), |acc, (re, replacement)| {
            re.replace_all(&acc, *replacement).into_owned()
        })
}
