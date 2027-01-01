//! A span for a child process the tool runs, such as the command
//! `nospan exec` wraps.

mod attributes;
mod span;
mod start;

pub(crate) use attributes::base_name;
pub use span::CommandSpan;
pub use start::start_command;
