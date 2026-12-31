//! Scrubbing for log values: the name rules first, then the value scrubber.

use std::collections::HashMap;

use opentelemetry::{Key, logs::AnyValue};

use crate::{names::is_sensitive_name, scrub};

const REDACTED: &str = "REDACTED";

/// `REDACTED` under a sensitive key; otherwise the value, scrubbed.
pub(crate) fn for_key(key: &str, value: AnyValue) -> AnyValue {
    if is_sensitive_name(key) {
        return AnyValue::from(REDACTED);
    }
    scrubbed(value)
}

/// Strings go through the scrubber; lists and maps are scrubbed inside,
/// map entries by their key too. Numbers, booleans and bytes pass.
pub(crate) fn scrubbed(value: AnyValue) -> AnyValue {
    match value {
        AnyValue::String(text) => AnyValue::from(scrub(text.as_str())),
        AnyValue::ListAny(items) => {
            AnyValue::ListAny(Box::new(items.into_iter().map(scrubbed).collect()))
        }
        AnyValue::Map(map) => AnyValue::Map(Box::new(scrub_map(*map))),
        other => other,
    }
}

fn scrub_map(map: HashMap<Key, AnyValue>) -> HashMap<Key, AnyValue> {
    map.into_iter()
        .map(|(key, value)| {
            let value = for_key(key.as_str(), value);
            (key, value)
        })
        .collect()
}
