//! Arguments of `nospan exec`.

use std::ffi::OsString;

use clap::{Args, ValueEnum};

#[derive(Debug, Args)]
pub struct ExecArgs {
    /// The most recorded about the command; NOSPAN_CAPTURE can lower it.
    /// `names` records only the executable name and argument count;
    /// `redacted` adds the arguments, with secrets replaced (best effort).
    #[arg(long, value_enum, default_value_t = ExecCapture::Names)]
    pub capture: ExecCapture,
    /// The command and its arguments, after `--`.
    #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
    #[arg(value_name = "CMD")]
    pub command: Vec<OsString>,
}

/// Capture levels that make sense for a command nospan does not instrument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ExecCapture {
    Off,
    Names,
    Redacted,
}

impl From<ExecCapture> for nospan::Capture {
    fn from(level: ExecCapture) -> Self {
        match level {
            ExecCapture::Off => nospan::Capture::Off,
            ExecCapture::Names => nospan::Capture::Names,
            ExecCapture::Redacted => nospan::Capture::Redacted,
        }
    }
}
