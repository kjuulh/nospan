//! `nospan exec -- <cmd> [args…]`: runs a command as a transparent wrapper.
//! stdin, stdout and stderr are inherited, the exit code is passed through
//! (128+n for a signal), and missing commands exit 127, as in a shell.
//! The command gets a CLIENT span (`Telemetry::start_command`) and a
//! TRACEPARENT for it; see design §12.

pub mod args;
mod forward;
pub mod outcome;

use std::process::{Child, Command};

use nospan::Telemetry;

use args::ExecArgs;
use outcome::Ended;

/// Runs the wrapped command and returns the exit code for nospan.
pub fn exec(args: &ExecArgs, tel: &Telemetry) -> i32 {
    let Some((program, rest)) = args.command.split_first() else {
        return 2;
    };
    let span = tel.start_command(program, rest, args.capture.into());
    let mut cmd = Command::new(program);
    cmd.args(rest);
    span.propagate(&mut cmd);
    forward::install();
    let ended = match cmd.spawn() {
        Ok(child) => {
            span.set_pid(child.id());
            wait(child)
        }
        Err(error) => {
            let ended = outcome::from_spawn_error(&error);
            eprintln!("nospan: {}: {error}", program.to_string_lossy());
            ended
        }
    };
    span.end(ended.code, ended.error_type.as_deref());
    if let Some(error_type) = &ended.error_type {
        tel.set_error_type(error_type);
    }
    ended.code
}

fn wait(mut child: Child) -> Ended {
    forward::watch(child.id());
    match child.wait() {
        Ok(status) => outcome::from_status(status),
        Err(error) => {
            eprintln!("nospan: waiting for the command: {error}");
            outcome::wait_failed()
        }
    }
}
