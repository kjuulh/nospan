//! `nospan traceparent`: output shape, validation and parent reuse.

mod support;

use nospan_cli::{
    ids::{IdError, parse_hex_id, random_hex_id},
    traceparent::{Parent, Request, build, parse_parent},
};
use support::nospan;

const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-00";
const TRACE: &str = "0af7651916cd43dd8448eb211c80319c";

fn fields(value: &str) -> Vec<String> {
    value.trim().split('-').map(str::to_owned).collect()
}

fn stdout(args: &[&str], env: &[(&str, &str)]) -> String {
    let out = nospan(args, env);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf8")
}

#[test]
fn prints_a_fresh_sampled_traceparent() {
    let value = stdout(&["traceparent"], &[]);
    let f = fields(&value);
    assert_eq!(f.len(), 4);
    assert_eq!((f[0].as_str(), f[3].as_str()), ("00", "01"));
    assert!(parse_hex_id(&f[1], 32).is_ok_and(|id| id == f[1]));
    assert!(parse_hex_id(&f[2], 16).is_ok_and(|id| id == f[2]));
    assert_ne!(fields(&stdout(&["traceparent"], &[]))[1], f[1]);
}

#[test]
fn explicit_trace_id_is_lowercased_and_flag_honored() {
    let upper = TRACE.to_ascii_uppercase();
    let f = fields(&stdout(
        &["traceparent", "--trace-id", &upper, "--not-sampled"],
        &[],
    ));
    assert_eq!((f[1].as_str(), f[3].as_str()), (TRACE, "00"));
}

#[test]
fn invalid_trace_ids_exit_2() {
    for bad in [
        "0".repeat(32),
        "abc".to_owned(),
        "g".repeat(32),
        "a".repeat(33),
    ] {
        let out = nospan(&["traceparent", "--trace-id", &bad], &[]);
        assert_eq!(out.status.code(), Some(2), "{bad}");
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn reuses_incoming_trace_and_sampled_flag() {
    let f = fields(&stdout(&["traceparent"], &[("TRACEPARENT", PARENT)]));
    assert_eq!((f[1].as_str(), f[3].as_str()), (TRACE, "00"));
    assert_ne!(f[2], "b7ad6b7169203331");
    let f = fields(&stdout(
        &["traceparent", "--sampled"],
        &[("TRACEPARENT", PARENT)],
    ));
    assert_eq!((f[1].as_str(), f[3].as_str()), (TRACE, "01"));
}

#[test]
fn explicit_trace_id_wins_over_incoming() {
    let other = "4bf92f3577b34da6a3ce929d0e0e4736";
    let request = Request {
        trace_id: Some(other.to_owned()),
        sampled: None,
    };
    let f = fields(&build(&request, Some(PARENT)).expect("valid"));
    assert_eq!((f[1].as_str(), f[3].as_str()), (other, "01"));
}

#[test]
fn invalid_incoming_is_ignored() {
    let f = fields(&stdout(&["traceparent"], &[("TRACEPARENT", "garbage")]));
    assert_ne!(f[1], TRACE);
    assert_eq!(f[3], "01");
}

#[test]
fn parses_parents_per_w3c() {
    let parent = Parent {
        trace_id: TRACE.to_owned(),
        sampled: true,
    };
    let ok = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
    assert_eq!(parse_parent(ok), Some(parent.clone()));
    let future = "cc-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-09-extra";
    assert_eq!(parse_parent(future), Some(parent));
    for bad in [
        "ff-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01",
        "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01-extra",
        "00-0AF7651916CD43DD8448EB211C80319C-b7ad6b7169203331-01",
        "00-00000000000000000000000000000000-b7ad6b7169203331-01",
        "00-0af7651916cd43dd8448eb211c80319c-0000000000000000-01",
        "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-0",
        "00-0af7651916cd43dd8448eb211c80319c-b7ad6b716920333-01x",
        "",
    ] {
        assert_eq!(parse_parent(bad), None, "{bad}");
    }
}

#[test]
fn id_validation_errors() {
    assert_eq!(
        parse_hex_id("ab", 16),
        Err(IdError::Length {
            expected: 16,
            actual: 2
        })
    );
    assert_eq!(parse_hex_id(&"z".repeat(16), 16), Err(IdError::NotHex));
    assert_eq!(parse_hex_id(&"0".repeat(16), 16), Err(IdError::AllZero));
    let id = random_hex_id(16);
    assert_eq!(parse_hex_id(&id, 16), Ok(id));
}
