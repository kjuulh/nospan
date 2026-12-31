//! The three OTLP signals and their names and bundle codes.

/// An OTLP signal; each has its own spool subdirectory and `/v1/<signal>` path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Signal {
    Traces,
    Logs,
    Metrics,
}

impl Signal {
    /// All signals, in the order files are shipped.
    pub const ALL: [Signal; 3] = [Signal::Traces, Signal::Logs, Signal::Metrics];

    /// Directory name and OTLP path segment.
    pub fn as_str(self) -> &'static str {
        match self {
            Signal::Traces => "traces",
            Signal::Logs => "logs",
            Signal::Metrics => "metrics",
        }
    }

    /// The record tag in a bundle (`spec/spool.md`).
    pub fn code(self) -> u8 {
        self as u8 + 1
    }

    /// The signal for a bundle record tag.
    pub fn from_code(code: u8) -> Option<Signal> {
        Signal::ALL.get(usize::from(code).checked_sub(1)?).copied()
    }
}
