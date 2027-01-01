//! flush_on_signals and exit_by_signal: each test re-runs this binary as a
//! child tool, signals it, and checks it died by that signal after spooling
//! its invocation span.
#![cfg(unix)]

mod support;

use std::{
    io::{BufRead, BufReader},
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use nospan::Config;
use support::{int, spool, string};

const CASE: &str = "NOSPAN_IT_SIGNAL_CASE";
const SPOOL: &str = "NOSPAN_IT_SIGNAL_SPOOL";

/// In the child: starts telemetry spooling to the parent's directory.
fn start() -> nospan::Telemetry {
    let dir = std::env::var(SPOOL).unwrap();
    nospan::init_with_env(Config::new("demo", "1"), move |key| match key {
        "OTEL_EXPORTER_OTLP_ENDPOINT" => Some("http://127.0.0.1:1".into()),
        "NOSPAN_SPOOL" => Some(dir.clone()),
        _ => None,
    })
}

/// In the child: tells the parent it is ready, then waits to be signalled.
fn ready_and_wait() -> ! {
    println!("ready");
    std::thread::sleep(std::time::Duration::from_secs(30));
    std::process::exit(0)
}

/// In the parent: runs `test` as a child, sends it `signals` once it is
/// ready, and returns the signal it died by and its spool.
fn run(test: &str, signals: &[i32]) -> (Option<i32>, PathBuf) {
    let dir = spool::scratch();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .env(CASE, test)
        .env(SPOOL, &dir)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    let ready = out
        .lines()
        .map_while(Result::ok)
        .any(|line| line.ends_with("ready"));
    assert!(ready, "child never got ready");
    for &signal in signals {
        // SAFETY: signals the child this test spawned.
        unsafe { libc::kill(child.id() as i32, signal) };
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    (child.wait().unwrap().signal(), dir)
}

fn is_child(test: &str) -> bool {
    std::env::var(CASE).is_ok_and(|case| case == test)
}

fn assert_spooled(dir: &Path, code: i64, error_type: &str) {
    let spans = spool::spans(dir);
    assert_eq!(spans.len(), 1);
    assert_eq!(int(&spans[0].attributes, "process.exit.code"), Some(code));
    assert_eq!(
        string(&spans[0].attributes, "error.type").as_deref(),
        Some(error_type)
    );
}

#[test]
fn sigterm_flushes_then_kills_by_sigterm() {
    if is_child("sigterm_flushes_then_kills_by_sigterm") {
        let _tel = start();
        nospan::flush_on_signals();
        ready_and_wait();
    }
    let (signal, dir) = run("sigterm_flushes_then_kills_by_sigterm", &[libc::SIGTERM]);
    assert_eq!(signal, Some(libc::SIGTERM));
    assert_spooled(&dir, 143, "signal_15");
}

#[test]
fn signals_the_tool_ignores_stay_ignored() {
    if is_child("signals_the_tool_ignores_stay_ignored") {
        // SAFETY: sets a standard disposition in the child tool.
        unsafe { libc::signal(libc::SIGHUP, libc::SIG_IGN) };
        let _tel = start();
        nospan::flush_on_signals();
        ready_and_wait();
    }
    let signals = [libc::SIGHUP, libc::SIGINT];
    let (signal, dir) = run("signals_the_tool_ignores_stay_ignored", &signals);
    assert_eq!(signal, Some(libc::SIGINT));
    assert_spooled(&dir, 130, "signal_2");
}

#[test]
fn exit_by_signal_from_the_tools_own_handler() {
    if is_child("exit_by_signal_from_the_tools_own_handler") {
        let _tel = start();
        println!("ready");
        nospan::exit_by_signal(libc::SIGINT);
    }
    let (signal, dir) = run("exit_by_signal_from_the_tools_own_handler", &[]);
    assert_eq!(signal, Some(libc::SIGINT));
    assert_spooled(&dir, 130, "signal_2");
}

#[test]
fn off_installs_nothing() {
    if is_child("off_installs_nothing") {
        let _tel = nospan::init_with_env(Config::new("demo", "1"), |_| None);
        nospan::flush_on_signals();
        ready_and_wait();
    }
    let (signal, dir) = run("off_installs_nothing", &[libc::SIGTERM]);
    assert_eq!(signal, Some(libc::SIGTERM));
    assert!(spool::spans(&dir).is_empty());
}
