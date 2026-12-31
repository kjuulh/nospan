//! `nospan exec`: a transparent wrapper. Exit codes pass through, signals
//! become 128+n, missing commands exit 127, and without telemetry config the
//! child still runs and inherits TRACEPARENT untouched.
#![cfg(unix)]

mod support;

use std::{
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use support::{nospan, temp_dir};

const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

fn path() -> String {
    std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_owned())
}

fn exec_sh(script: &str, env: &[(&str, &str)]) -> std::process::Output {
    let path = path();
    let mut env = env.to_vec();
    env.push(("PATH", &path));
    nospan(&["exec", "--", "sh", "-c", script], &env)
}

#[test]
fn passes_the_exit_code_through() {
    for code in [0, 1, 3, 42] {
        let out = exec_sh(&format!("exit {code}"), &[]);
        assert_eq!(out.status.code(), Some(code));
    }
}

#[test]
fn passes_stdio_and_arguments_through() {
    let out = exec_sh("echo out; echo err >&2", &[]);
    assert_eq!(out.stdout, b"out\n");
    assert_eq!(out.stderr, b"err\n");
}

#[test]
fn a_signal_exits_128_plus_n() {
    let out = exec_sh("kill -TERM $$", &[]);
    assert_eq!(out.status.code(), Some(128 + 15));
    let out = exec_sh("kill -KILL $$", &[]);
    assert_eq!(out.status.code(), Some(128 + 9));
}

#[test]
fn a_missing_command_exits_127() {
    let path = path();
    let out = nospan(
        &["exec", "--", "nospan-no-such-command"],
        &[("PATH", &path)],
    );
    assert_eq!(out.status.code(), Some(127));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("nospan-no-such-command"), "{stderr}");
}

#[test]
fn inert_without_config_and_traceparent_untouched() {
    let out = exec_sh("printf %s \"$TRACEPARENT\"", &[("TRACEPARENT", PARENT)]);
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), PARENT);
}

/// Starts `nospan exec -- sh -c '…; exec sleep 30'` and returns once the
/// child runs, so nospan's handlers are in place.
fn spawn_sleeper(name: &str) -> Child {
    let dir = temp_dir(name);
    let marker = dir.join("started");
    let script = format!("touch '{}'; exec sleep 30", marker.display());
    let wrapper = Command::new(env!("CARGO_BIN_EXE_nospan"))
        .args(["exec", "--", "sh", "-c", &script])
        .env_clear()
        .env("PATH", path())
        .stdout(Stdio::null())
        .spawn()
        .expect("run nospan");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !marker.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    wrapper
}

fn send(signal: &str, child: &Child) {
    let pid = child.id().to_string();
    let status = Command::new("kill").args([signal, &pid]).status();
    assert!(status.expect("run kill").success());
}

#[test]
fn forwards_sigterm_to_the_child() {
    let mut wrapper = spawn_sleeper("exec-forward");
    send("-TERM", &wrapper);
    let status = wrapper.wait().expect("wait for nospan");
    assert_eq!(status.code(), Some(128 + 15), "nospan survives and reports");
}

#[test]
fn sigint_is_left_to_the_process_group() {
    let mut wrapper = spawn_sleeper("exec-sigint");
    send("-INT", &wrapper);
    thread::sleep(Duration::from_millis(200));
    let running = wrapper.try_wait().expect("poll nospan").is_none();
    send("-TERM", &wrapper);
    let status = wrapper.wait().expect("wait for nospan");
    assert!(
        running,
        "SIGINT to nospan alone neither kills it nor the child"
    );
    assert_eq!(status.code(), Some(128 + 15));
}
