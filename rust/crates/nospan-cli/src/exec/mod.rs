//! `nospan exec -- <cmd> [args…]`: runs a command as a transparent wrapper.
//! stdin, stdout and stderr are inherited, the exit code is passed through
//! (128+n for a signal), and missing commands exit 127, as in a shell.

mod forward;
pub mod outcome;

use std::process::{Child, Command};

use nospan::Telemetry;

use crate::args::ExecArgs;
use outcome::Ended;

/// Runs the wrapped command and returns the exit code for nospan.
pub fn exec(args: &ExecArgs, tel: &Telemetry) -> i32 {
    let Some((program, rest)) = args.command.split_first() else {
        return 2;
    };
    let mut cmd = Command::new(program);
    cmd.args(rest);
    forward::install();
    let ended = match cmd.spawn() {
        Ok(child) => wait(child),
        Err(error) => {
            let ended = outcome::from_spawn_error(&error);
            eprintln!("nospan: {}: {error}", program.to_string_lossy());
            ended
        }
    };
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
