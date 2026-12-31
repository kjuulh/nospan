//! Export problems are counted (spool drops) and kept quiet. With
//! `OTEL_LOG_LEVEL=debug` they are also printed to stderr, scrubbed, since
//! error text can carry URLs.

use std::fmt::Display;

use crate::{scrub, signal::Signal};

/// Where one signal's transport reports problems.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Report {
    pub signal: Signal,
    pub debug: bool,
}

impl Report {
    pub fn problem(&self, what: impl Display) {
        if self.debug {
            eprintln!(
                "nospan: {} export: {}",
                self.signal.name(),
                scrub(&what.to_string())
            );
        }
    }
}
