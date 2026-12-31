//! clap integration: parses arguments and records the command path and the
//! names of the flags given on the command line.

use std::{ffi::OsString, process::ExitCode};

use clap::{ArgMatches, Command, Parser, parser::ValueSource};

use crate::Telemetry;

impl Telemetry {
    /// Parses `std::env::args_os()`. On `--help`, `--version` or a usage error
    /// it prints as clap would, ends the span (exit 0 or 2) and returns the
    /// exit code for `main`.
    pub fn parse<C: Parser>(&self) -> Result<C, ExitCode> {
        self.parse_from(std::env::args_os())
    }

    /// Like [`Telemetry::parse`] with explicit arguments.
    pub fn parse_from<C, I, T>(&self, args: I) -> Result<C, ExitCode>
    where
        C: Parser,
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let mut cmd = C::command();
        let parsed = cmd.try_get_matches_from_mut(args).and_then(|matches| {
            let (path, flags) = invocation(&cmd, &matches);
            self.record_invocation(&path, &flags);
            C::from_arg_matches(&matches).map_err(|e| e.format(&mut cmd))
        });
        parsed.map_err(|error| {
            let _ = error.print();
            self.end(error.exit_code())
        })
    }
}

/// The subcommand path and the flags set on the command line at each level.
fn invocation(root: &Command, matches: &ArgMatches) -> (Vec<String>, Vec<String>) {
    let mut path = vec![root.get_name().to_owned()];
    let mut flags = Vec::new();
    let (mut cmd, mut matches) = (root, matches);
    loop {
        collect_flags(cmd, matches, &mut flags);
        let Some((name, sub_matches)) = matches.subcommand() else {
            break;
        };
        let Some(sub) = cmd.find_subcommand(name) else {
            break;
        };
        path.push(name.to_owned());
        (cmd, matches) = (sub, sub_matches);
    }
    (path, flags)
}

fn collect_flags(cmd: &Command, matches: &ArgMatches, out: &mut Vec<String>) {
    for id in matches.ids() {
        if matches.value_source(id.as_str()) != Some(ValueSource::CommandLine) {
            continue;
        }
        let Some(arg) = cmd.get_arguments().find(|arg| arg.get_id() == id) else {
            continue;
        };
        if let Some(long) = arg.get_long() {
            out.push(format!("--{long}"));
        } else if let Some(short) = arg.get_short() {
            out.push(format!("-{short}"));
        }
    }
}
