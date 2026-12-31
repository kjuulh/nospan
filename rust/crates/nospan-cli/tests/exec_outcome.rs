//! Exit codes and `error.type` for a wrapped command, as a shell would
//! report them.
#![cfg(unix)]

use std::{io, os::unix::process::ExitStatusExt, process::ExitStatus};

use nospan_cli::exec::outcome::{Ended, from_spawn_error, from_status, wait_failed};

fn ended(code: i32, error_type: Option<&str>) -> Ended {
    Ended {
        code,
        error_type: error_type.map(str::to_owned),
    }
}

#[test]
fn success_has_no_error_type() {
    assert_eq!(from_status(ExitStatus::from_raw(0)), ended(0, None));
}

#[test]
fn a_non_zero_exit_is_exit_n() {
    let status = ExitStatus::from_raw(3 << 8);
    assert_eq!(from_status(status), ended(3, Some("exit_3")));
}

#[test]
fn a_signal_is_128_plus_n() {
    let status = ExitStatus::from_raw(15);
    assert_eq!(from_status(status), ended(143, Some("signal_15")));
}

#[test]
fn spawn_errors_follow_the_shell() {
    let not_found = io::Error::from(io::ErrorKind::NotFound);
    assert_eq!(from_spawn_error(&not_found), ended(127, Some("not_found")));
    let denied = io::Error::from(io::ErrorKind::PermissionDenied);
    let expected = ended(126, Some("permission_denied"));
    assert_eq!(from_spawn_error(&denied), expected);
    let other = io::Error::other("boom");
    assert_eq!(from_spawn_error(&other), ended(126, Some("spawn_failed")));
}

#[test]
fn a_failed_wait_exits_1() {
    assert_eq!(wait_failed(), ended(1, Some("wait_failed")));
}
