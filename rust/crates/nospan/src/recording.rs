//! What the tool reports about the invocation while it runs.

use std::fmt::Display;

use crate::Telemetry;

impl Telemetry {
    /// Records the command path (`["tool", "deploy"]`) and the names of the
    /// flags that were set (`["--dry-run"]`). Never pass values.
    pub fn record_invocation(&self, path: &[String], flags: &[String]) {
        if let Some(state) = &self.state {
            state.record_invocation(path, flags);
        }
    }

    /// Records the values of a flag that was set (`"--env"`, `["prod"]`).
    /// Only kept at [`crate::Capture::Allowlist`] for flags marked safe with
    /// [`Config::allow_flag`], and always scrubbed.
    pub fn record_flag_values(&self, flag: &str, values: &[String]) {
        if let Some(state) = &self.state {
            state.record_flag_values(flag, values);
        }
    }

    /// Names short flags and the long flags they stand for
    /// (`[('p', "password")]`), so [`crate::Capture::Redacted`] hides
    /// `-p hunter2` like `--password hunter2`. The clap integration does
    /// this itself. Ignored below `Redacted`.
    pub fn short_flags(&self, aliases: &[(char, &str)]) {
        if let Some(state) = &self.state {
            state.short_flags(aliases);
        }
    }

    #[cfg(feature = "clap")]
    pub(crate) fn wants_flag_values(&self, flag: &str) -> bool {
        self.state
            .as_ref()
            .is_some_and(|s| s.wants_flag_values(flag))
    }

    /// Records why the invocation failed. At the end, this process's
    /// argument values (4+ characters, not subcommands or recorded
    /// allowlisted values) become `REDACTED`, `$HOME` becomes `~`, and the
    /// message is scrubbed of secrets.
    pub fn fail(&self, error: impl Display) {
        if let Some(state) = &self.state {
            state.fail(&error.to_string());
        }
    }

    /// Sets a low-cardinality `error.type` (default `exit_<code>`).
    pub fn set_error_type(&self, error_type: &str) {
        if let Some(state) = &self.state {
            state.set_error_type(error_type);
        }
    }
}
