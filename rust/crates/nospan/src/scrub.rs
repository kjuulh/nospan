//! Removes secrets from free text (error messages, status descriptions).
//!
//! The Go library carries the same rules; `spec/redaction-vectors.json` holds
//! the cases both must pass.

use std::sync::LazyLock;

use regex::Regex;

const PEM: &str = r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----";
const AUTH_SCHEME: &str = r"(?i)\b(Bearer|Basic)\s+[A-Za-z0-9._~+/=\-]+";
const URL_USERINFO: &str = r"(?i)\b([a-z][a-z0-9+.\-]*://)[^/\s:@]+(?::[^/\s@]*)?@";
const QUERY_KEY: &str = r"(?i)([?&](?:X-Amz-Signature|X-Amz-Credential|X-Amz-Security-Token|AWSAccessKeyId|Signature|sig|X-Goog-Signature|token|access_token|api_key|apikey|key|password|secret|code)=)[^&#\s]*";
const ASSIGNMENT: &str = r#"(?i)((?:^|[^A-Za-z0-9])[A-Za-z0-9_\-]*?(?:PASSWORD|PASSWD|PASSPHRASE|SECRET|TOKEN|API[_\-]?KEY|PRIVATE[_\-]?KEY|CREDENTIALS?)[A-Za-z0-9_\-]*\s*[=:]\s*)(?:"[^"]*"|'[^']*'|[^\s&"']+)"#;
const TOKEN_SHAPE: &str = r"\b(?:(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|glpat-[A-Za-z0-9_\-]{20,}|xox[abprs]-[A-Za-z0-9\-]{10,}|sk-[A-Za-z0-9_\-]{20,}|(?:AKIA|ASIA)[A-Z0-9]{16}|eyJ[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+)";

/// Rules in the order they apply, with their replacements.
const RULES: [(&str, &str); 6] = [
    (PEM, "REDACTED"),
    (AUTH_SCHEME, "${1} REDACTED"),
    (URL_USERINFO, "${1}REDACTED:REDACTED@"),
    (QUERY_KEY, "${1}REDACTED"),
    (ASSIGNMENT, "${1}REDACTED"),
    (TOKEN_SHAPE, "REDACTED"),
];

static COMPILED: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    RULES
        .iter()
        .map(|(pattern, replacement)| (Regex::new(pattern).expect("valid rule"), *replacement))
        .collect()
});

/// Replaces credentials in URLs, sensitive query values, `name=value`
/// assignments with sensitive names, auth headers and well-known token shapes
/// with `REDACTED`.
pub fn scrub(text: &str) -> String {
    COMPILED
        .iter()
        .fold(text.to_owned(), |acc, (re, replacement)| {
            re.replace_all(&acc, *replacement).into_owned()
        })
}
