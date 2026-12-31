//! A log record whose body and attributes are scrubbed as they are set.

use std::{borrow::Cow, time::SystemTime};

use opentelemetry::{
    Key, SpanId, TraceFlags, TraceId,
    logs::{AnyValue, LogRecord, Severity},
};
use opentelemetry_sdk::logs::SdkLogRecord;

use super::value;

#[derive(Debug, Clone)]
pub(crate) struct ScrubbedRecord(pub SdkLogRecord);

/// Setters that pass straight through to the SDK record.
macro_rules! pass_through {
    ($($name:ident: $ty:ty),* $(,)?) => {
        $(fn $name(&mut self, value: $ty) {
            self.0.$name(value);
        })*
    };
}

impl LogRecord for ScrubbedRecord {
    pass_through!(
        set_event_name: &'static str,
        set_timestamp: SystemTime,
        set_observed_timestamp: SystemTime,
        set_severity_text: &'static str,
        set_severity_number: Severity,
    );

    fn set_target<T: Into<Cow<'static, str>>>(&mut self, target: T) {
        self.0.set_target(target);
    }

    fn set_body(&mut self, body: AnyValue) {
        self.0.set_body(value::scrubbed(body));
    }

    fn add_attributes<I, K, V>(&mut self, attributes: I)
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<Key>,
        V: Into<AnyValue>,
    {
        for (key, value) in attributes {
            self.add_attribute(key, value);
        }
    }

    fn add_attribute<K: Into<Key>, V: Into<AnyValue>>(&mut self, key: K, value: V) {
        let key = key.into();
        let value = value::for_key(key.as_str(), value.into());
        self.0.add_attribute(key, value);
    }

    fn set_trace_context(&mut self, trace_id: TraceId, span_id: SpanId, flags: Option<TraceFlags>) {
        self.0.set_trace_context(trace_id, span_id, flags);
    }
}
