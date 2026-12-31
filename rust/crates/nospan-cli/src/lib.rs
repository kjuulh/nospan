//! Library half of the `nospan` companion CLI, so tests can call the
//! commands directly. The binary is `src/main.rs`.

pub mod args;
pub mod atomic;
pub mod bundle;
pub mod delivery;
pub mod exec;
pub mod ids;
pub mod otlp;
pub mod percent;
pub mod run;
pub mod ship;
pub mod signal;
pub mod spool;
pub mod traceparent;
