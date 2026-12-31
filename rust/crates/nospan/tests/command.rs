//! Spans for child processes the tool runs (`nospan exec`).

mod support;

use std::{
    ffi::{OsStr, OsString},
    process::Command,
};

use nospan::{Capture, Config};
use support::{Collector, PARENT, hex, int, string, strings};

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

fn env_value(cmd: &Command, key: &str) -> Option<String> {
    cmd.get_envs()
        .find(|(k, _)| *k == OsStr::new(key))
        .and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
}

#[test]
fn command_span_is_a_client_child_of_the_invocation() {
    let collector = Collector::start();
    let tel = nospan::init_with_env(
        Config::new("demo", "1"),
        collector.env(&[("TRACEPARENT", PARENT)]),
    );
    let span = tel.start_command(
        OsStr::new("/bin/deploy"),
        &args(&["--token", "x"]),
        Capture::Redacted,
    );
    let mut cmd = Command::new("true");
    span.propagate(&mut cmd);
    span.set_pid(42);
    span.end(3, None);
    let _ = tel.finish(0);

    let spans = collector.spans();
    let child = spans.iter().find(|s| s.name == "deploy").unwrap();
    let root = spans.iter().find(|s| s.name != "deploy").unwrap();
    assert_eq!(child.parent_span_id, root.span_id);
    assert_eq!(child.kind, 3, "client");
    let attrs = &child.attributes;
    assert_eq!(
        string(attrs, "process.executable.name").as_deref(),
        Some("deploy")
    );
    assert_eq!(
        string(attrs, "process.executable.path").as_deref(),
        Some("/bin/deploy")
    );
    assert_eq!(int(attrs, "process.pid"), Some(42));
    assert_eq!(int(attrs, "process.args_count"), Some(3));
    assert_eq!(int(attrs, "process.exit.code"), Some(3));
    assert_eq!(string(attrs, "error.type").as_deref(), Some("exit_3"));
    let argv = strings(attrs, "process.command_args").unwrap();
    assert_eq!(argv, ["/bin/deploy", "--token", "REDACTED"]);
    let expected = format!("00-{}-{}-01", hex(&child.trace_id), hex(&child.span_id));
    assert_eq!(env_value(&cmd, "TRACEPARENT"), Some(expected));
}

#[test]
fn levels_follow_the_ceiling_and_nospan_capture() {
    let collector = Collector::start();
    let env = collector.env(&[("NOSPAN_CAPTURE", "names")]);
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);
    tel.start_command(OsStr::new("ls"), &args(&["-l"]), Capture::Redacted)
        .end(0, None);
    tel.start_command(OsStr::new("ls"), &args(&["-l"]), Capture::Off)
        .end(1, Some("signal_9"));
    drop(tel.start_command(OsStr::new("ls"), &[], Capture::Names));
    let _ = tel.finish(0);

    let spans = collector.spans();
    let ls: Vec<_> = spans.iter().filter(|s| s.name == "ls").collect();
    assert_eq!(ls.len(), 3);
    let names = &ls[0].attributes;
    assert_eq!(int(names, "process.args_count"), Some(2));
    assert_eq!(
        strings(names, "process.command_args"),
        None,
        "lowered by env"
    );
    assert_eq!(string(names, "process.executable.path"), None);
    assert_eq!(string(names, "error.type"), None);
    let off = &ls[1].attributes;
    assert_eq!(int(off, "process.args_count"), None);
    assert_eq!(string(off, "error.type").as_deref(), Some("signal_9"));
    let dropped = &ls[2].attributes;
    assert_eq!(string(dropped, "error.type").as_deref(), Some("unfinished"));
    assert_eq!(int(dropped, "process.exit.code"), None);
}

#[test]
fn inert_when_off() {
    let tel = nospan::init_with_env(Config::new("demo", "1"), |_| None);
    let span = tel.start_command(OsStr::new("ls"), &[], Capture::Redacted);
    let mut cmd = Command::new("true");
    cmd.env("TRACEPARENT", PARENT);
    span.propagate(&mut cmd);
    span.end(0, None);
    assert_eq!(env_value(&cmd, "TRACEPARENT").as_deref(), Some(PARENT));
}

#[test]
fn allowlist_level_counts_args_and_relative_paths_are_paths() {
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let program = OsStr::new("./build.sh");
    tel.start_command(program, &args(&["--token", "x", "y"]), Capture::Allowlist)
        .end(0, None);
    let _ = tel.finish(0);

    let spans = collector.spans();
    let span = spans.iter().find(|s| s.name == "build.sh").unwrap();
    let attrs = &span.attributes;
    assert_eq!(
        string(attrs, "process.executable.path").as_deref(),
        Some("./build.sh")
    );
    assert_eq!(int(attrs, "process.args_count"), Some(4));
    assert_eq!(strings(attrs, "process.command_args"), None);
    assert_eq!(int(attrs, "process.exit.code"), Some(0));
    assert_eq!(
        span.status.as_ref().map_or(0, |s| s.code),
        0,
        "unset status"
    );
}

#[test]
fn inert_span_ignores_pid_and_drop() {
    let tel = nospan::init_with_env(Config::new("demo", "1"), |_| None);
    let span = tel.start_command(OsStr::new("/bin/ls"), &args(&["-l"]), Capture::Names);
    span.set_pid(7);
    drop(span);
    assert!(!tel.is_enabled());
}
