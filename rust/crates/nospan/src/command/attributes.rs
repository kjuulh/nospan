//! What a command span records, by capture level.

use std::{
    ffi::{OsStr, OsString},
    path::Path,
};

use opentelemetry::KeyValue;

use crate::{Capture, process, redact::ArgRules};

/// Only for a program given as a path; a bare name would need a `PATH` lookup.
fn executable_path(program: &OsStr) -> Option<KeyValue> {
    let path = crate::scrub::local_path(&program.to_string_lossy());
    let is_path = Path::new(program).components().count() > 1;
    is_path.then(|| KeyValue::new("process.executable.path", path))
}

pub(crate) fn base_name(program: &OsStr) -> String {
    let name = Path::new(program).file_name().unwrap_or(program);
    name.to_string_lossy().into_owned()
}

pub(super) fn attributes(
    name: String,
    program: &OsStr,
    args: &[OsString],
    level: Capture,
) -> Vec<KeyValue> {
    let mut attrs = vec![KeyValue::new("process.executable.name", name)];
    attrs.extend(executable_path(program));
    if level >= Capture::Names {
        let count = i64::try_from(args.len() + 1).unwrap_or(i64::MAX);
        attrs.push(KeyValue::new("process.args_count", count));
    }
    if level == Capture::Redacted {
        let argv = [&[program.to_owned()], args].concat();
        attrs.push(process::command_args(&argv, &ArgRules::default()));
    }
    attrs
}
