//! Command-line arguments.

use std::{ffi::OsString, path::PathBuf};

use clap::{Args, Parser, Subcommand};

/// Companion CLI for nospan: mint TRACEPARENT values and ship spooled OTLP
/// files.
#[derive(Debug, Parser)]
#[command(name = "nospan", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Print a new TRACEPARENT value (00-<trace>-<span>-<flags>).
    ///
    /// Without --trace-id, a valid incoming TRACEPARENT's trace id (and
    /// sampled flag) is reused, so a script step stays in the same trace.
    Traceparent(TraceparentArgs),
    /// Send a spool directory or a bundle to an OTLP/HTTP endpoint.
    ///
    /// For a spool, 2xx deletes the file, other 4xx moves it to
    /// <dir>/failed/<signal>/, and 429, 5xx or a network error keeps it and
    /// stops the run. A bundle is never modified; see --failed-out.
    Ship(ShipArgs),
    /// Pack a spool directory into one bundle file that `ship` can replay.
    Bundle(BundleArgs),
    /// Run a command in a span, as a transparent wrapper.
    ///
    /// The command inherits stdin, stdout, stderr and the environment, plus
    /// a TRACEPARENT for its span. nospan exits with the command's exit code
    /// (128+n for signal n, 127 when the command is not found).
    Exec(ExecArgs),
}

#[derive(Debug, Args)]
pub struct TraceparentArgs {
    /// Trace id to use: 32 hex characters, not all zero.
    #[arg(long, value_name = "32HEX")]
    pub trace_id: Option<String>,
    /// Set the sampled flag (01).
    #[arg(long, conflicts_with = "not_sampled")]
    pub sampled: bool,
    /// Clear the sampled flag (00).
    #[arg(long)]
    pub not_sampled: bool,
}

impl TraceparentArgs {
    /// The explicit sampled choice, if any.
    pub fn sampled(&self) -> Option<bool> {
        match (self.sampled, self.not_sampled) {
            (true, _) => Some(true),
            (_, true) => Some(false),
            _ => None,
        }
    }
}

#[derive(Debug, Args)]
pub struct ShipArgs {
    /// Spool directory (holds traces/, logs/, metrics/) or a bundle file.
    pub input: PathBuf,
    /// Base OTLP/HTTP URL; /v1/<signal> is appended. Defaults to the
    /// OTEL_EXPORTER_OTLP_*ENDPOINT variables.
    #[arg(long, value_name = "URL")]
    pub endpoint: Option<String>,
    /// Bundle input only: write the records that were not delivered to a
    /// new bundle at FILE.
    #[arg(long, value_name = "FILE")]
    pub failed_out: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct BundleArgs {
    /// Spool directory (holds traces/, logs/, metrics/).
    pub dir: PathBuf,
    /// Bundle file to write (written as <FILE>.tmp, then renamed).
    #[arg(long, short, value_name = "FILE")]
    pub output: PathBuf,
    /// Delete the bundled spool files after the bundle is in place.
    #[arg(long)]
    pub remove: bool,
}

#[derive(Debug, Args)]
pub struct ExecArgs {
    /// The command and its arguments, after `--`.
    #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
    #[arg(value_name = "CMD")]
    pub command: Vec<OsString>,
}
