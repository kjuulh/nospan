//! What the tool tells the library about itself.

use crate::{Capture, allowlist::Allowlist};

/// Static facts about the tool, set in code.
#[derive(Debug, Clone)]
pub struct Config {
    pub(crate) service_name: String,
    pub(crate) service_version: String,
    capture: Option<Capture>,
    pub(crate) allowlist: Allowlist,
    pub(crate) metrics: bool,
    #[cfg(feature = "tracing")]
    pub(crate) trace_level: tracing::Level,
}

impl Config {
    /// `name` becomes `service.name` unless `OTEL_SERVICE_NAME` or
    /// `OTEL_RESOURCE_ATTRIBUTES` sets it. `version` becomes `service.version`.
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            service_name: name.into(),
            service_version: version.into(),
            capture: None,
            allowlist: Allowlist::default(),
            metrics: false,
            #[cfg(feature = "tracing")]
            trace_level: tracing::Level::INFO,
        }
    }

    /// The most this tool allows to be recorded. Defaults to
    /// [`Capture::Names`], or [`Capture::Allowlist`] once a flag is
    /// allowlisted. An explicit level always wins.
    pub fn capture(mut self, capture: Capture) -> Self {
        self.capture = Some(capture);
        self
    }

    /// The code-side ceiling, before `NOSPAN_CAPTURE` can lower it.
    pub(crate) fn ceiling(&self) -> Capture {
        let default = if self.allowlist.is_empty() {
            Capture::default()
        } else {
            Capture::Allowlist
        };
        self.capture.unwrap_or(default)
    }

    /// Marks a flag (`"env"` or `"--env"`) safe: its value, when set, is
    /// recorded as `nospan.cli.flag.env`, through the value scrubber. Raises
    /// the default ceiling to [`Capture::Allowlist`] unless
    /// [`Config::capture`] sets one. Ignored when the name looks sensitive (`token`,
    /// `password`, …; see [`crate::is_sensitive_name`]).
    pub fn allow_flag(mut self, flag: &str) -> Self {
        self.allowlist.allow(flag, false);
        self
    }

    /// **Unsafe:** like [`Config::allow_flag`], but records the value even
    /// when the flag name looks sensitive. Only the value scrubber stands
    /// between the value and the telemetry backend, and it only knows
    /// common secret shapes. Use it only for flags you know carry no secret.
    pub fn force_allow_flag(mut self, flag: &str) -> Self {
        self.allowlist.allow(flag, true);
        self
    }

    /// The least severe `tracing` spans and events [`crate::Telemetry::layer`]
    /// exports. Defaults to INFO. The export stack's own targets (`hyper`,
    /// `reqwest`, `h2`, `tonic`, `tower`, `rustls`, `opentelemetry*`) are
    /// never exported.
    #[cfg(feature = "tracing")]
    pub fn trace_level(mut self, level: tracing::Level) -> Self {
        self.trace_level = level;
        self
    }

    /// Opts in to SDK metrics: `nospan.command.duration` (histogram, s) and
    /// `nospan.command.invocations` (counter), exported once at `finish`
    /// with delta temporality to the same destination as the other signals.
    /// Off by default; RED metrics can also come from spans in a collector.
    #[cfg(feature = "metrics")]
    pub fn metrics(mut self, enabled: bool) -> Self {
        self.metrics = enabled;
        self
    }
}
