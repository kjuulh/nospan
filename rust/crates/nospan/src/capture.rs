//! How much of an invocation is recorded.

/// The most an invocation may record. The tool author sets the ceiling in
/// code. `NOSPAN_CAPTURE` can lower it but never raise it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Capture {
    /// Only the executable name and the exit code.
    Off,
    /// Also the command path (`tool deploy apply`) and the names of the
    /// flags that were set. No values.
    #[default]
    Names,
    /// Also the values of the flags marked safe with
    /// [`Config::allow_flag`](crate::Config::allow_flag), through the value
    /// scrubber, as `nospan.cli.flag.<flag>`.
    Allowlist,
}

/// `NOSPAN_CAPTURE` values (case-insensitive).
const LEVELS: [(&str, Capture); 3] = [
    ("off", Capture::Off),
    ("names", Capture::Names),
    ("allowlist", Capture::Allowlist),
];

impl Capture {
    /// Applies the `NOSPAN_CAPTURE` value. Unknown values and levels above
    /// the ceiling keep the ceiling.
    pub(crate) fn lowered_by(self, value: Option<&str>) -> Capture {
        let value = value.map(|v| v.trim().to_ascii_lowercase());
        let requested = LEVELS
            .iter()
            .find(|(name, _)| value.as_deref() == Some(*name))
            .map(|(_, level)| *level);
        requested.map_or(self, |level| self.min(level))
    }
}
