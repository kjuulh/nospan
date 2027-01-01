//! Removes secrets from free text (error messages, status descriptions).
//!
//! The Go library carries the same rules; `spec/redaction-vectors.json` holds
//! the cases both must pass.

mod bounded;
mod echo;
mod home;
mod rules;
mod status;
#[cfg(test)]
mod tests;

pub(crate) use home::local_path;
pub(crate) use rules::REDACTED;
pub use rules::scrub;
pub(crate) use status::status_message;
