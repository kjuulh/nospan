//! The handle a tool holds for the lifetime of `main`.

use std::{fmt::Display, process::ExitCode, sync::Arc};

use opentelemetry::{Context, ContextGuard, global};

use crate::{
    Config, carrier, panic, pipeline, root,
    settings::{self, Destination},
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
    let Destination::Otlp { traces_url } = &settings.destination else {
        return Telemetry::disabled();
    };
    let Some(provider) = pipeline::build(&config, traces_url, settings.flush_timeout, &env) else {
        return Telemetry::disabled();
    };
    global::set_tracer_provider(provider.clone());
    let cx = root::start(&provider, &carrier::extract(&env));
    let capture = config.capture.lowered_by(settings.capture.as_deref());
    let state = Arc::new(State::new(
        cx.clone(),
        provider,
        capture,
        settings.flush_timeout,
    ));
    panic::install(state.clone());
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

    /// The context holding the invocation span (empty when disabled).
    pub fn context(&self) -> Context {
        self.state
            .as_ref()
            .map_or_else(Context::new, |s| s.cx.clone())
    }

    /// Records the command path (`["tool", "deploy"]`) and the names of the
    /// flags that were set (`["--dry-run"]`). Never pass values.
    pub fn record_invocation(&self, path: &[String], flags: &[String]) {
        if let Some(state) = &self.state {
            state.record_invocation(path, flags);
        }
    }

    /// Records why the invocation failed. The message is scrubbed of secrets.
    pub fn fail(&self, error: impl Display) {
        if let Some(state) = &self.state {
            state.fail(&error.to_string());
        }
    }

    /// Sets a low-cardinality `error.type` (default `exit_<code>`).
    pub fn set_error_type(&self, error_type: &str) {
        if let Some(state) = &self.state {
            state.set_error_type(error_type);
        }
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
