//! What the tool tells the library about itself.

use crate::{Capture, allowlist::Allowlist};

/// Static facts about the tool, set in code.
#[derive(Debug, Clone)]
pub struct Config {
    pub(crate) service_name: String,
    pub(crate) service_version: String,
    pub(crate) capture: Capture,
    pub(crate) allowlist: Allowlist,
    pub(crate) metrics: bool,
}

impl Config {
    /// `name` becomes `service.name` unless `OTEL_SERVICE_NAME` or
    /// `OTEL_RESOURCE_ATTRIBUTES` sets it. `version` becomes `service.version`.
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            service_name: name.into(),
            service_version: version.into(),
            capture: Capture::default(),
            allowlist: Allowlist::default(),
            metrics: false,
        }
    }

    /// The most this tool allows to be recorded. Defaults to [`Capture::Names`].
    pub fn capture(mut self, capture: Capture) -> Self {
        self.capture = capture;
        self
    }

    /// Marks a flag (`"env"` or `"--env"`) safe: at [`Capture::Allowlist`]
    /// its value, when set, is recorded as `nospan.cli.flag.env`, through the
    /// value scrubber. Ignored when the name looks sensitive (`token`,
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
