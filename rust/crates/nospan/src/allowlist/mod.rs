//! Flags whose values the tool author marked safe to record.

use std::collections::BTreeMap;

use opentelemetry::{Array, KeyValue, StringValue, Value};

use crate::{names::is_sensitive_name, scrub};

/// Flag name (without leading dashes) → whether it was forced past the
/// sensitive-name check.
#[derive(Debug, Clone, Default)]
pub(crate) struct Allowlist(BTreeMap<String, bool>);

impl Allowlist {
    pub fn allow(&mut self, flag: &str, force: bool) {
        let forced = self.0.entry(bare(flag).to_owned()).or_default();
        *forced |= force;
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Allowlisted, and either not sensitive by name or forced.
    pub fn permits(&self, flag: &str) -> bool {
        let flag = bare(flag);
        self.0
            .get(flag)
            .is_some_and(|forced| *forced || !is_sensitive_name(flag))
    }

    /// `nospan.cli.flag.<flag>` with the scrubbed value (a string array for
    /// several values), or `None` if the flag may not be recorded.
    pub fn attribute(&self, flag: &str, values: &[String]) -> Option<KeyValue> {
        if !self.permits(flag) || values.is_empty() {
            return None;
        }
        let key = format!("nospan.cli.flag.{}", bare(flag));
        Some(KeyValue::new(key, scrubbed(values)))
    }
}

/// One value as a string, several as a string array.
fn scrubbed(values: &[String]) -> Value {
    let mut scrubbed: Vec<StringValue> = values.iter().map(|v| scrub(v).into()).collect();
    match scrubbed.len() {
        1 => Value::String(scrubbed.remove(0)),
        _ => Value::Array(Array::String(scrubbed)),
    }
}

fn bare(flag: &str) -> &str {
    flag.trim_start_matches('-')
}

#[cfg(test)]
mod tests;
