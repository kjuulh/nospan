//! Scrubbing for span attributes: the same rule as log values (design §2.3),
//! for the SDK's attribute type.

use opentelemetry::{Array, KeyValue, StringValue, Value};

use crate::{names::is_sensitive_name, scrub, scrub::REDACTED};

/// Every value scrubbed; with `keys`, values under sensitive names become
/// `REDACTED` first.
pub(super) fn scrubbed(attributes: Vec<KeyValue>, keys: bool) -> Vec<KeyValue> {
    attributes
        .into_iter()
        .map(|kv| {
            let value = if keys && is_sensitive_name(kv.key.as_str()) {
                Value::from(REDACTED)
            } else {
                value_scrubbed(kv.value)
            };
            KeyValue::new(kv.key, value)
        })
        .collect()
}

/// Strings and string arrays go through the scrubber; numbers and booleans
/// pass.
fn value_scrubbed(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(text_scrubbed(text)),
        Value::Array(Array::String(items)) => Value::Array(Array::String(
            items.into_iter().map(text_scrubbed).collect(),
        )),
        other => other,
    }
}

fn text_scrubbed(text: StringValue) -> StringValue {
    scrub(text.as_str()).into()
}
