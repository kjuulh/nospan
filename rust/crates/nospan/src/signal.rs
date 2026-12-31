//! The three OTLP signals and the environment variables that configure each.

/// An OTLP signal. Its name is the spool directory and the URL path segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signal {
    Traces,
    Logs,
    #[cfg_attr(not(feature = "metrics"), allow(dead_code))]
    Metrics,
}

impl Signal {
    pub fn name(self) -> &'static str {
        match self {
            Signal::Traces => "traces",
            Signal::Logs => "logs",
            Signal::Metrics => "metrics",
        }
    }

    /// `OTEL_TRACES_EXPORTER` and friends.
    pub fn exporter_var(self) -> String {
        format!("OTEL_{}_EXPORTER", self.upper())
    }

    /// `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` and friends.
    pub fn endpoint_var(self) -> String {
        format!("OTEL_EXPORTER_OTLP_{}_ENDPOINT", self.upper())
    }

    /// `OTEL_EXPORTER_OTLP_TRACES_TIMEOUT` and friends.
    pub fn timeout_var(self) -> String {
        format!("OTEL_EXPORTER_OTLP_{}_TIMEOUT", self.upper())
    }

    /// `OTEL_EXPORTER_OTLP_TRACES_PROTOCOL` and friends.
    pub fn protocol_var(self) -> String {
        format!("OTEL_EXPORTER_OTLP_{}_PROTOCOL", self.upper())
    }

    fn upper(self) -> String {
        self.name().to_ascii_uppercase()
    }
}
