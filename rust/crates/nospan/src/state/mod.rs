//! The live invocation: its span, provider and how it ends. Shared between
//! the handle and the panic hook, and ends exactly once.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use crate::{Capture, allowlist::Allowlist, pipeline::Pipelines};

mod outcome;
mod record;

use opentelemetry::{Context, trace::TraceContextExt};
pub(crate) use outcome::Outcome;

pub(crate) struct State {
    pub cx: Context,
    pub pipelines: Pipelines,
    pub capture: Capture,
    pub allowlist: Allowlist,
    pub timeout: Duration,
    pub(super) failure: Mutex<Option<String>>,
    pub(super) error_type: Mutex<Option<String>>,
    /// The command path, once recorded; a metrics attribute.
    pub(super) command: Mutex<Option<String>>,
    finished: AtomicBool,
}

impl State {
    pub fn new(
        cx: Context,
        pipelines: Pipelines,
        capture: Capture,
        allowlist: Allowlist,
        timeout: Duration,
    ) -> Self {
        Self {
            cx,
            pipelines,
            capture,
            allowlist,
            timeout,
            failure: Mutex::default(),
            error_type: Mutex::default(),
            command: Mutex::default(),
            finished: AtomicBool::new(false),
        }
    }

    pub fn finish(&self, outcome: Outcome) {
        if self.finished.swap(true, Ordering::SeqCst) {
            return;
        }
        let span = self.cx.span();
        let error_type = lock(&self.error_type).take();
        let failure = lock(&self.failure).take();
        #[cfg_attr(not(feature = "metrics"), allow(unused_variables))]
        let error_type = outcome.mark(&span, error_type, failure);
        span.end();
        #[cfg(feature = "metrics")]
        if let Some(metrics) = &self.pipelines.metrics {
            metrics.record(lock(&self.command).as_deref(), error_type.as_deref());
        }
        self.pipelines.shutdown(self.timeout);
    }
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
