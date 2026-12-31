//! How an invocation ended, and what that means for its span.

use opentelemetry::{
    KeyValue,
    trace::{SpanRef, Status},
};

/// How the invocation ended.
pub(crate) enum Outcome {
    Exit(i32),
    Panic,
    Unfinished,
}

impl Outcome {
    /// The process exit code, unknown when unfinished.
    fn code(&self) -> Option<i32> {
        match self {
            Outcome::Exit(code) => Some(*code),
            Outcome::Panic => Some(101),
            Outcome::Unfinished => None,
        }
    }

    /// `error.type` when the tool set none.
    fn error_type(&self) -> String {
        match self {
            Outcome::Exit(code) => format!("exit_{code}"),
            Outcome::Panic => "panic".to_owned(),
            Outcome::Unfinished => "unfinished".to_owned(),
        }
    }

    /// Sets the exit code and, unless it is 0, `error.type` (the tool's, or
    /// one derived from the outcome) and the error status, described by the
    /// already scrubbed `failure` or else by the error type.
    /// Returns the `error.type` it set.
    pub(super) fn mark(
        &self,
        span: &SpanRef,
        error_type: Option<String>,
        failure: Option<String>,
    ) -> Option<String> {
        let code = self.code();
        if let Some(code) = code {
            span.set_attribute(KeyValue::new("process.exit.code", i64::from(code)));
        }
        if code == Some(0) {
            return None;
        }
        let error_type = error_type.unwrap_or_else(|| self.error_type());
        let description = failure.unwrap_or_else(|| error_type.clone());
        span.set_attribute(KeyValue::new("error.type", error_type.clone()));
        span.set_status(Status::error(description));
        Some(error_type)
    }
}
