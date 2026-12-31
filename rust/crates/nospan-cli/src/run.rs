//! Runs one parsed command and returns its exit code.
//!
//! Exit codes: 0 success; 1 `ship` left files undelivered or `bundle`
//! failed; 2 invalid input or configuration (as clap uses for usage errors).
//! `exec` returns the wrapped command's code instead (see [`crate::exec`]).

use std::io::Write;

use nospan::Telemetry;

use crate::{
    args::{BundleArgs, Command, ShipArgs, TraceparentArgs},
    bundle, exec,
    otlp::Lookup,
    ship,
    traceparent::{self, Request},
};

/// Runs `command`, printing results to stdout and errors to stderr.
pub fn run(command: &Command, tel: &Telemetry, env: Lookup) -> i32 {
    let result = match command {
        Command::Traceparent(args) => traceparent_cmd(args, env),
        Command::Ship(args) => ship_cmd(args, env),
        Command::Bundle(args) => bundle_cmd(args),
        Command::Exec(args) => return exec::exec(args, tel),
    };
    match result {
        Ok(()) => 0,
        Err((code, message)) => {
            eprintln!("nospan: {message}");
            tel.fail(&message);
            code
        }
    }
}

type CmdResult = Result<(), (i32, String)>;

fn traceparent_cmd(args: &TraceparentArgs, env: Lookup) -> CmdResult {
    let request = Request {
        trace_id: args.trace_id.clone(),
        sampled: args.sampled(),
    };
    let value = traceparent::build(&request, env("TRACEPARENT").as_deref())
        .map_err(|e| (2, format!("invalid --trace-id: {e}")))?;
    writeln!(std::io::stdout(), "{value}").map_err(|e| (1, e.to_string()))
}

fn ship_cmd(args: &ShipArgs, env: Lookup) -> CmdResult {
    let (input, failed_out) = (&args.input, args.failed_out.as_deref());
    let report = ship::ship_path(input, args.endpoint.as_deref(), env, failed_out)
        .map_err(|e| (e.exit_code(), e.to_string()))?;
    eprintln!(
        "nospan: shipped {}, kept {}, failed {}",
        report.shipped, report.kept, report.failed
    );
    ship_result(&report)
}

fn ship_result(report: &ship::Report) -> CmdResult {
    match (&report.stopped, report.is_complete()) {
        (_, true) => Ok(()),
        (Some(reason), _) => Err((1, format!("stopped on a retryable error: {reason}"))),
        (None, _) => Err((1, format!("{} rejected by the endpoint", report.failed))),
    }
}

fn bundle_cmd(args: &BundleArgs) -> CmdResult {
    let summary = bundle::bundle(&args.dir, &args.output, args.remove)
        .map_err(|e| (1, format!("bundle: {e}")))?;
    eprintln!(
        "nospan: bundled {} record(s), removed {} file(s)",
        summary.records, summary.removed
    );
    Ok(())
}
