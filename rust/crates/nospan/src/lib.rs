//! OpenTelemetry for CLI tools.
//!
//! Each invocation becomes one span. If the parent process set `TRACEPARENT`,
//! the span joins that trace. Without a destination in the environment
//! (`OTEL_EXPORTER_OTLP_ENDPOINT` or `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`) the
//! library is inert: no exporter, no thread, no network.
//!
//! ```no_run
//! use std::process::ExitCode;
//!
//! fn main() -> ExitCode {
//!     let tel = nospan::init(nospan::Config::new("mytool", "0.1.0"));
//!     let code = 0; // run the tool
//!     tel.finish(code)
//! }
//! ```
//!
//! By default only the command path and the names of flags that were set are
//! recorded. Argument values, positional arguments and environment values are
//! never recorded. See the design notes in the repository.

mod allowlist;
#[cfg(any(test, feature = "metrics"))]
mod block;
mod capture;
mod carrier;
mod cicd;
#[cfg(feature = "clap")]
mod cli;
mod command;
mod config;
mod ending;
#[cfg(unix)]
mod interrupt;
#[cfg(feature = "tracing")]
mod layer;
mod live;
#[cfg(feature = "tracing")]
mod logs;
mod names;
mod panic;
mod pipeline;
mod process;
mod propagate;
mod recording;
mod redact;
mod root;
#[cfg(unix)]
mod runnable;
mod scrub;
mod settings;
mod signal;
mod spool;
mod state;
mod telemetry;
mod transport;

pub use capture::Capture;
pub use carrier::normalize_key;
pub use command::{CommandSpan, start_command};
pub use config::Config;
#[cfg(unix)]
pub use ending::exec;
pub use ending::{end, exit};
#[cfg(unix)]
pub use interrupt::{exit_by_signal, flush_on_signals};
pub use names::is_sensitive_name;
pub use propagate::{child_env, propagate};
pub use scrub::scrub;
pub use telemetry::{Telemetry, init, init_with_env};
