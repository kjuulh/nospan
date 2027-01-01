//! Process attributes from the CLI and process semantic conventions.

use std::{ffi::OsString, io::IsTerminal, path::Path};

use opentelemetry::{Array, KeyValue, StringValue, Value};

use crate::redact::ArgRules;

/// Base name of the running executable, falling back to `argv[0]`.
pub(crate) fn executable_name() -> String {
    let exe = std::env::current_exe().ok();
    let argv0 = std::env::args_os().next().map(Into::into);
    exe.or(argv0)
        .as_deref()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Attributes that never contain argument or environment values.
pub(crate) fn attributes() -> Vec<KeyValue> {
    let args_count = i64::try_from(std::env::args_os().len()).unwrap_or(i64::MAX);
    let mut attrs = vec![
        KeyValue::new("process.executable.name", executable_name()),
        KeyValue::new("process.pid", i64::from(std::process::id())),
        KeyValue::new("process.args_count", args_count),
        KeyValue::new("process.interactive", std::io::stdin().is_terminal()),
    ];
    if let Ok(path) = std::env::current_exe() {
        attrs.push(KeyValue::new(
            "process.executable.path",
            crate::scrub::local_path(&path.to_string_lossy()),
        ));
    }
    #[cfg(unix)]
    attrs.push(KeyValue::new(
        "process.parent_pid",
        i64::from(std::os::unix::process::parent_id()),
    ));
    attrs
}

/// `process.command_args` for [`crate::Capture::Redacted`]: every element
/// through the argv redaction rules.
pub(crate) fn command_args(args: &[OsString], rules: &ArgRules) -> KeyValue {
    let lossy: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let redacted: Vec<StringValue> = rules.redact(&lossy).into_iter().map(Into::into).collect();
    KeyValue::new(
        "process.command_args",
        Value::Array(Array::String(redacted)),
    )
}
