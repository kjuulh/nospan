//! One OTLP target per signal that has data to ship.

use super::report::ShipError;
use crate::{
    otlp::{self, Lookup, Target},
    spool::Signal,
};

/// Targets indexed by signal; only signals with data are resolved.
pub struct Targets([Option<Target>; 3]);

impl Targets {
    /// Resolves a target for each signal in `present`.
    pub fn resolve(
        present: impl IntoIterator<Item = Signal>,
        endpoint: Option<&str>,
        env: Lookup,
    ) -> Result<Self, ShipError> {
        let mut targets = [None, None, None];
        for signal in present {
            let target =
                otlp::target(signal, endpoint, env).ok_or(ShipError::NoEndpoint(signal))?;
            targets[signal as usize] = Some(target);
        }
        Ok(Self(targets))
    }

    /// The target for `signal`, which must have been in `present`.
    pub fn get(&self, signal: Signal) -> &Target {
        self.0[signal as usize]
            .as_ref()
            .expect("resolved for every signal with data")
    }
}
