//! The handle a tool holds for the lifetime of `main`.

use std::{process::ExitCode, sync::Arc};

use opentelemetry::{Context, ContextGuard, global};

use crate::{
    Config, carrier, live, panic,
    pipeline::Pipelines,
    root, settings,
    state::{Outcome, State},
};

/// One invocation. Call [`Telemetry::finish`] (or [`Telemetry::exit`]) at the
/// end of `main`; `std::process::exit` skips destructors.
pub struct Telemetry {
    pub(crate) state: Option<Arc<State>>,
    _guard: Option<ContextGuard>,
}

/// Starts telemetry from the process environment.
pub fn init(config: Config) -> Telemetry {
    init_with_env(config, |key| std::env::var(key).ok())
}

/// Starts telemetry with an explicit environment lookup (useful in tests).
pub fn init_with_env(config: Config, env: impl Fn(&str) -> Option<String>) -> Telemetry {
    let settings = settings::resolve(&env);
    let Some(pipelines) = Pipelines::build(&config, &settings, &env) else {
        return Telemetry::disabled();
    };
    global::set_tracer_provider(pipelines.tracer.clone());
    let cx = root::start(&pipelines.tracer, &carrier::extract(&env), &env);
    let capture = config.ceiling().lowered_by(settings.capture.as_deref());
    let state = Arc::new(State::new(
        cx.clone(),
        pipelines,
        capture,
        config.allowlist,
        settings.flush_timeout,
        settings.capture.clone(),
    ));
    panic::install(state.clone());
    live::install(&state);
    Telemetry {
        state: Some(state),
        _guard: Some(cx.attach()),
    }
}

impl Telemetry {
    fn disabled() -> Self {
        Self {
            state: None,
            _guard: None,
        }
    }

    /// Whether spans are being exported.
    pub fn is_enabled(&self) -> bool {
        self.state.is_some()
    }

    /// Export batches this process lost because the spool (`NOSPAN_SPOOL`)
    /// was full (64 MiB or 10,000 files) or could not be written. Always 0
    /// without a spool. Drops are never printed unless `OTEL_LOG_LEVEL=debug`.
    pub fn dropped(&self) -> u64 {
        let spool = self.state.as_ref().and_then(|s| s.pipelines.spool.as_ref());
        spool.map_or(0, |spool| spool.dropped())
    }

    /// The context holding the invocation span (empty when disabled).
    pub fn context(&self) -> Context {
        self.state
            .as_ref()
            .map_or_else(Context::new, |s| s.cx.clone())
    }

    /// Ends the span with `code`, flushes within the deadline and returns the
    /// exit code for `main`.
    pub fn finish(self, code: i32) -> ExitCode {
        self.end(code)
    }

    /// Like [`Telemetry::finish`], then exits the process.
    pub fn exit(self, code: i32) -> ! {
        let _ = self.end(code);
        std::process::exit(code)
    }

    pub(crate) fn end(&self, code: i32) -> ExitCode {
        if let Some(state) = &self.state {
            state.finish(Outcome::Exit(code));
        }
        ExitCode::from(code as u8)
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        if let Some(state) = &self.state {
            state.finish(Outcome::Unfinished);
        }
    }
}
