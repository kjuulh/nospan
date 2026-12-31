//! The live invocation: its span, provider and how it ends. Shared between
//! the handle and the panic hook, and ends exactly once.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use opentelemetry::{
    Array, Context, KeyValue, StringValue, Value,
    trace::{Status, TraceContextExt},
};
use opentelemetry_sdk::trace::SdkTracerProvider;

use crate::{Capture, scrub};

/// How the invocation ended.
pub(crate) enum Outcome {
    Exit(i32),
    Panic,
    Unfinished,
}

pub(crate) struct State {
    pub cx: Context,
    pub provider: SdkTracerProvider,
    pub capture: Capture,
    pub timeout: Duration,
    failure: Mutex<Option<String>>,
    error_type: Mutex<Option<String>>,
    finished: AtomicBool,
}

impl State {
    pub fn new(
        cx: Context,
        provider: SdkTracerProvider,
        capture: Capture,
        timeout: Duration,
    ) -> Self {
        Self {
            cx,
            provider,
            capture,
            timeout,
            failure: Mutex::default(),
            error_type: Mutex::default(),
            finished: AtomicBool::new(false),
        }
    }

    pub fn record_invocation(&self, path: &[String], flags: &[String]) {
        if self.capture == Capture::Off || path.is_empty() {
            return;
        }
        let span = self.cx.span();
        let command = path.join(" ");
        span.update_name(command.clone());
        span.set_attribute(KeyValue::new("nospan.cli.command", command));
        let flags: Vec<StringValue> = flags.iter().cloned().map(Into::into).collect();
        span.set_attribute(KeyValue::new(
            "nospan.cli.flags",
            Value::Array(Array::String(flags)),
        ));
    }

    pub fn fail(&self, message: &str) {
        *lock(&self.failure) = Some(scrub(message));
    }

    pub fn set_error_type(&self, error_type: &str) {
        *lock(&self.error_type) = Some(error_type.to_owned());
    }

    pub fn finish(&self, outcome: Outcome) {
        if self.finished.swap(true, Ordering::SeqCst) {
            return;
        }
        let span = self.cx.span();
        let (code, fallback) = match outcome {
            Outcome::Exit(code) => (Some(code), format!("exit_{code}")),
            Outcome::Panic => (Some(101), "panic".to_owned()),
            Outcome::Unfinished => (None, "unfinished".to_owned()),
        };
        if let Some(code) = code {
            span.set_attribute(KeyValue::new("process.exit.code", i64::from(code)));
        }
        if code != Some(0) {
            let error_type = lock(&self.error_type).take().unwrap_or(fallback);
            let description = lock(&self.failure)
                .take()
                .unwrap_or_else(|| error_type.clone());
            span.set_attribute(KeyValue::new("error.type", error_type));
            span.set_status(Status::error(description));
        }
        span.end();
        let _ = self.provider.shutdown_with_timeout(self.timeout);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
