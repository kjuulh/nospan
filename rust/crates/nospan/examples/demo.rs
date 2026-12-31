//! Runs an optional child command as a child span and exits with its code.
//!
//! ```sh
//! OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318 \
//!   cargo run --example demo -- --verbose -- ls -l
//! ```

use std::process::{Command, ExitCode};

use clap::Parser;

#[derive(Parser)]
#[command(name = "demo-rs")]
struct Cli {
    /// Ignored; shows up as a recorded flag name.
    #[arg(long)]
    verbose: bool,
    /// Command to run as a child, after `--`.
    #[arg(last = true)]
    child: Vec<String>,
}

fn main() -> ExitCode {
    let tel = nospan::init(nospan::Config::new("demo-rs", env!("CARGO_PKG_VERSION")));
    let cli: Cli = match tel.parse() {
        Ok(cli) => cli,
        Err(code) => return code,
    };
    let code = match cli.child.split_first() {
        Some((program, args)) => {
            let mut cmd = Command::new(program);
            cmd.args(args);
            nospan::propagate(&mut cmd);
            cmd.status()
                .map_or(127, |status| status.code().unwrap_or(1))
        }
        None => 0,
    };
    tel.finish(code)
}
