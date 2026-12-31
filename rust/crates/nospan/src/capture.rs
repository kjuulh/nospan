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
}

impl Capture {
    /// Applies the `NOSPAN_CAPTURE` value. Unknown values and levels above
    /// the ceiling keep the ceiling.
    pub(crate) fn lowered_by(self, value: Option<&str>) -> Capture {
        let requested = match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("off") => Capture::Off,
            Some("names") => Capture::Names,
            _ => return self,
        };
        self.min(requested)
    }
}
