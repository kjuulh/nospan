//! Library half of the `nospan` companion CLI, so tests can call the
//! commands directly. The binary is `src/main.rs`.

pub mod args;
pub mod bundle;
pub mod compress;
pub mod delivery;
pub mod ids;
pub mod otlp;
pub mod percent;
pub mod run;
pub mod ship;
pub mod spool;
pub mod traceparent;
