//! What the tool tells the library about itself.

use crate::Capture;

/// Static facts about the tool, set in code.
#[derive(Debug, Clone)]
pub struct Config {
    pub(crate) service_name: String,
    pub(crate) service_version: String,
    pub(crate) capture: Capture,
}

impl Config {
    /// `name` becomes `service.name` unless `OTEL_SERVICE_NAME` or
    /// `OTEL_RESOURCE_ATTRIBUTES` sets it. `version` becomes `service.version`.
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            service_name: name.into(),
            service_version: version.into(),
            capture: Capture::default(),
        }
    }

    /// The most this tool allows to be recorded. Defaults to [`Capture::Names`].
    pub fn capture(mut self, capture: Capture) -> Self {
        self.capture = capture;
        self
    }
}
