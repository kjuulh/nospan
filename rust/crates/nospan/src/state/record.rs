//! What the tool reports while it runs, applied to the invocation span.

use opentelemetry::{Array, KeyValue, StringValue, Value, trace::TraceContextExt};

use super::{State, lock};
use crate::Capture;

impl State {
    pub fn record_invocation(&self, path: &[String], flags: &[String]) {
        if self.capture == Capture::Off || path.is_empty() {
            return;
        }
        lock(&self.known).path = path.to_vec();
        let span = self.cx.span();
        let command = path.join(" ");
        span.update_name(command.clone());
        span.set_attribute(KeyValue::new("nospan.cli.command", command.clone()));
        *lock(&self.command) = Some(command);
        let flags: Vec<StringValue> = flags.iter().cloned().map(Into::into).collect();
        span.set_attribute(KeyValue::new(
            "nospan.cli.flags",
            Value::Array(Array::String(flags)),
        ));
    }

    pub fn record_flag_values(&self, flag: &str, values: &[String]) {
        if self.capture < Capture::Allowlist {
            return;
        }
        if let Some(attribute) = self.allowlist.attribute(flag, values) {
            self.cx.span().set_attribute(attribute);
            lock(&self.known).allowed.extend_from_slice(values);
        }
    }

    /// Whether `flag`'s values would be recorded, so callers can skip
    /// reading them otherwise.
    #[cfg(feature = "clap")]
    pub fn wants_flag_values(&self, flag: &str) -> bool {
        self.capture >= Capture::Allowlist && self.allowlist.permits(flag)
    }

    /// Kept raw until the end: see `failure_description`.
    pub fn fail(&self, message: &str) {
        *lock(&self.failure) = Some(message.to_owned());
    }

    pub fn set_error_type(&self, error_type: &str) {
        *lock(&self.error_type) = Some(error_type.to_owned());
    }
}
