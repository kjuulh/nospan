//! clap integration: parses arguments and records the command path, the
//! names of the flags given on the command line and, at
//! [`crate::Capture::Allowlist`], the values of allowlisted flags.

use std::{ffi::OsString, process::ExitCode};

use clap::{ArgMatches, Command, Parser};

use crate::Telemetry;

mod invocation;
mod shorts;

use invocation::{Invocation, invocation};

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
            self.record_matches(&cmd, &matches);
            C::from_arg_matches(&matches).map_err(|e| e.format(&mut cmd))
        });
        parsed.map_err(|error| {
            let _ = error.print();
            self.end(error.exit_code())
        })
    }

    /// Records what [`Telemetry::parse_from`] records, for tools that match
    /// with their own `clap::Command` and handle usage errors themselves:
    /// the command path, the names of flags set on the command line, the
    /// values of allowlisted flags and the short flags of sensitive ones.
    /// `cmd` is the command the matches came from (after matching, so clap
    /// has built it). Call it again after a re-parse: the last call wins.
    pub fn record_matches(&self, cmd: &Command, matches: &ArgMatches) {
        self.record(&invocation(cmd, matches, &|flag| {
            self.wants_flag_values(flag)
        }));
    }

    fn record(&self, invocation: &Invocation) {
        self.record_invocation(&invocation.path, &invocation.flags);
        let shorts: Vec<(char, &str)> = invocation
            .shorts
            .iter()
            .map(|(short, long)| (*short, long.as_str()))
            .collect();
        self.short_flags(&shorts);
        for (flag, values) in &invocation.values {
            self.record_flag_values(flag, values);
        }
    }
}

#[cfg(test)]
mod tests;
