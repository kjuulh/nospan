//! `nospan exec` with telemetry on: the wrapped command gets a CLIENT span
//! in the incoming trace, and the child's TRACEPARENT points at that span.
#![cfg(unix)]

mod support;

use std::{process::Output, thread, time::Duration};

use support::{nospan, stub::Stub};

const TRACE: &str = "0af7651916cd43dd8448eb211c80319c";
const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

/// Runs `nospan <args>` against a stub collector; returns its output and
/// every exported trace body, concatenated.
fn traced(args: &[&str], extra: &[(&str, &str)]) -> (Output, Vec<u8>) {
    let stub = Stub::start(&[200]);
    let path = std::env::var("PATH").unwrap_or_default();
    let mut env = vec![
        ("OTEL_EXPORTER_OTLP_ENDPOINT", stub.url.as_str()),
        ("TRACEPARENT", PARENT),
        ("PATH", path.as_str()),
    ];
    env.extend_from_slice(extra);
    let out = nospan(args, &env);
    for _ in 0..50 {
        if !stub.requests().is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let traces = stub.requests().into_iter();
    let body = traces
        .filter(|r| r.path == "/v1/traces")
        .flat_map(|r| r.body);
    (out, body.collect())
}

fn contains(body: &[u8], needle: &[u8]) -> bool {
    body.windows(needle.len()).any(|w| w == needle)
}

fn unhex(hex: &str) -> Vec<u8> {
    let byte = |i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex");
    (0..hex.len()).step_by(2).map(byte).collect()
}

#[test]
fn the_child_joins_the_trace_under_the_command_span() {
    let script = "printf %s \"$TRACEPARENT\"; exit 3";
    let (out, body) = traced(&["exec", "--", "sh", "-c", script], &[]);
    assert_eq!(out.status.code(), Some(3));
    let child = String::from_utf8(out.stdout).expect("utf8");
    let fields: Vec<&str> = child.split('-').collect();
    assert_eq!(fields.len(), 4, "{child}");
    assert_eq!(fields[1], TRACE, "same trace as the incoming context");
    assert_ne!(fields[2], "b7ad6b7169203331", "a new parent span");
    assert!(contains(&body, &unhex(fields[2])), "the span was exported");
    assert!(contains(&body, b"process.exit.code"));
    assert!(contains(&body, b"exit_3"));
}

#[test]
fn a_signal_is_recorded_as_signal_n() {
    let (out, body) = traced(&["exec", "--", "sh", "-c", "kill -TERM $$"], &[]);
    assert_eq!(out.status.code(), Some(143));
    assert!(contains(&body, b"signal_15"));
}

#[test]
fn a_missing_command_is_recorded_as_not_found() {
    let (out, body) = traced(&["exec", "--", "nospan-no-such-command"], &[]);
    assert_eq!(out.status.code(), Some(127));
    assert!(contains(&body, b"not_found"));
    assert!(contains(&body, b"nospan-no-such-command"), "the span name");
}

#[test]
fn arguments_are_not_recorded_by_default() {
    let args = ["exec", "--", "sh", "-c", "exit 0", "sh", "--token=hunter2"];
    let (out, body) = traced(&args, &[]);
    assert!(out.status.success());
    assert!(contains(&body, b"process.args_count"));
    assert!(!contains(&body, b"hunter2"));
    assert!(!contains(&body, b"process.command_args"));
}

#[test]
fn capture_redacted_records_redacted_arguments() {
    let args = ["exec", "--capture", "redacted", "--", "sh", "-c", "exit 0"];
    let args = [&args[..], &["sh", "--token=hunter2"]].concat();
    let (_, body) = traced(&args, &[]);
    assert!(contains(&body, b"process.command_args"));
    assert!(contains(&body, b"--token=REDACTED"));
    assert!(!contains(&body, b"hunter2"));
    let (_, body) = traced(&args, &[("NOSPAN_CAPTURE", "names")]);
    assert!(!contains(&body, b"process.command_args"), "env lowers it");
}
