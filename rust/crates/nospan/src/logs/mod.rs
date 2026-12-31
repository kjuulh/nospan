//! A logger provider that scrubs every record before the SDK sees it. The
//! tracing bridge writes through these wrappers, so nothing unscrubbed
//! reaches a processor, exporter or spool file.

mod record;
mod value;

use opentelemetry::{
    InstrumentationScope,
    logs::{Logger, LoggerProvider, Severity},
};
use opentelemetry_sdk::logs::{SdkLogger, SdkLoggerProvider};

pub(crate) use record::ScrubbedRecord;

#[derive(Debug, Clone)]
pub(crate) struct ScrubbedProvider(pub SdkLoggerProvider);

#[derive(Debug, Clone)]
pub(crate) struct ScrubbedLogger(SdkLogger);

impl LoggerProvider for ScrubbedProvider {
    type Logger = ScrubbedLogger;

    fn logger_with_scope(&self, scope: InstrumentationScope) -> ScrubbedLogger {
        ScrubbedLogger(self.0.logger_with_scope(scope))
    }
}

impl Logger for ScrubbedLogger {
    type LogRecord = ScrubbedRecord;

    fn create_log_record(&self) -> ScrubbedRecord {
        ScrubbedRecord(self.0.create_log_record())
    }

    fn emit(&self, record: ScrubbedRecord) {
        self.0.emit(record.0);
    }

    fn event_enabled(&self, level: Severity, target: &str, name: Option<&str>) -> bool {
        self.0.event_enabled(level, target, name)
    }
}

#[cfg(test)]
mod tests;
